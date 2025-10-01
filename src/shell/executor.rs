use crate::commands::*;
use crate::jobs::*;
use crate::scripting::runner::run_file;
use crate::scripting::envvars::ScriptEnv;
use crate::shell::parser::{parse_line, Command as ParsedCommand, Redirection, Pipeline};
use std::env;
use std::fs::OpenOptions;

use std::process::{Command, Stdio};
use std::os::unix::process::CommandExt;
use crate::shell::signals::{CTRL_Z_PRESSED, send_signal_to_job};
use nix::sys::signal::Signal;
use nix::unistd::Pid;
use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};

pub fn execute_line(line: &str) -> Result<(), String> {
    let job_table = init_job_table();
    execute_line_with_job_table(line, &job_table)
}

pub fn execute_line_with_job_table(line: &str, job_table: &JobTable) -> Result<(), String> {
    let trimmed = line.trim();

    // Quick support for one-line C-style for loops: for ((i = 0 ; i < 5 ; i++)); do echo $i; done
    if trimmed.starts_with("for ") && trimmed.contains("((") && trimmed.contains("));") && trimmed.contains("do") && trimmed.ends_with("done") {
        return execute_for_oneliner(trimmed);
    }

    // Handle semicolon-separated commands
    let commands: Vec<&str> = trimmed.split(';').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();

    for cmd in commands {
        // Check if this is a variable assignment
        if let Some((var_name, var_value)) = crate::shell::parser::is_variable_assignment(cmd) {
            // This is a variable assignment, not a command
            // For now, we'll handle it by setting the variable in the environment
            // In a real shell, this would be persistent across commands
            unsafe {
                std::env::set_var(&var_name, &var_value);
            }
            continue;
        }

        // Expand environment variables for this command
        let env = ScriptEnv::default();
        let expanded_cmd = env.expand(cmd);

        let command_line = parse_line(&expanded_cmd);

        for pipeline in command_line.pipelines {
            execute_pipeline_with_job_table(&pipeline, job_table)?;
        }
    }

    Ok(())
}

fn execute_for_oneliner(line: &str) -> Result<(), String> {
    // Expect format: for ((init ; cond ; incr)); do body ; ... ; done
    // Extract paren section and body
    let start = line.find("((").ok_or_else(|| "Invalid for loop".to_string())? + 2;
    let mid = line.find("));").ok_or_else(|| "Invalid for loop".to_string())?;
    let header = line[start..mid].trim();
    let after = &line[mid+3..];
    let do_pos = after.find("do").ok_or_else(|| "Invalid for loop".to_string())?;
    let body_part = &after[do_pos+2..];
    let body = body_part.strip_suffix("done").ok_or_else(|| "Invalid for loop".to_string())?.trim();

    let parts: Vec<&str> = header.split(';').map(|s| s.trim()).collect();
    if parts.len() != 3 { return Err("Invalid for loop header".to_string()); }
    let init = parts[0];
    let cond = parts[1];
    let incr = parts[2];

    // Parse init like i = 0 or i=0
    let mut envs = ScriptEnv::default();
    if let Some(eq) = init.find('=') {
        let var = init[..eq].replace(' ', "");
        let val = init[eq+1..].replace(' ', "");
        envs.vars.insert(var.clone(), val.clone());
    }

    // Split body on ';'
    let body_cmds: Vec<&str> = body.split(';').map(|s| s.trim()).filter(|s| !s.is_empty()).collect();

    // Loop
    let mut guard = 0usize;
    while eval_simple_condition(cond, &envs)? {
        for cmd in &body_cmds {
            let expanded = envs.expand(cmd);
            execute_line(&expanded)?;
        }
        apply_simple_increment(incr, &mut envs);
        guard += 1;
        if guard > 10_000 { break; }
    }
    Ok(())
}

fn eval_simple_condition(cond: &str, envs: &ScriptEnv) -> Result<bool, String> {
    let expanded = envs.expand(cond);
    let tokens: Vec<&str> = expanded.split_whitespace().collect();
    if tokens.len() != 3 { return Err("Invalid condition".to_string()); }
    let left = match tokens[0].parse::<i64>() {
        Ok(v) => v,
        Err(_) => envs.vars.get(tokens[0]).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0),
    };
    let op = tokens[1];
    let right = tokens[2].parse::<i64>().unwrap_or(0);
    Ok(match op { "<" => left < right, ">" => left > right, "==" => left == right, "!=" => left != right, "<=" => left <= right, ">=" => left >= right, _ => false })
}

fn apply_simple_increment(expr: &str, envs: &mut ScriptEnv) {
    // Support i++, i--, i+=N, i-=N
    let expr = expr.trim();
    if let Some(name) = expr.strip_suffix("++") {
        let v = envs.vars.get(name.trim()).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0) + 1;
        envs.vars.insert(name.trim().to_string(), v.to_string());
    } else if let Some(name) = expr.strip_suffix("--") {
        let v = envs.vars.get(name.trim()).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0) - 1;
        envs.vars.insert(name.trim().to_string(), v.to_string());
    } else if let Some((name, rest)) = expr.split_once("+=") {
        let add = rest.trim().parse::<i64>().unwrap_or(1);
        let v = envs.vars.get(name.trim()).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0) + add;
        envs.vars.insert(name.trim().to_string(), v.to_string());
    } else if let Some((name, rest)) = expr.split_once("-=") {
        let sub = rest.trim().parse::<i64>().unwrap_or(1);
        let v = envs.vars.get(name.trim()).and_then(|s| s.parse::<i64>().ok()).unwrap_or(0) - sub;
        envs.vars.insert(name.trim().to_string(), v.to_string());
    }
}

// pub fn execute_pipeline(pipeline: &Pipeline) -> Result<(), String> {
//     let job_table = init_job_table();
//     execute_pipeline_with_job_table(pipeline, &job_table)
// }

pub fn execute_pipeline_with_job_table(pipeline: &Pipeline, job_table: &JobTable) -> Result<(), String> {
    if pipeline.commands.is_empty() {
        return Ok(());
    }

    if pipeline.commands.len() == 1 {
        // Single command, no piping needed
        return execute_command_with_job_table(&pipeline.commands[0], job_table);
    }

    // Implement proper piping
    use std::process::ChildStdout;
    enum PrevOutput {
        Pipe(ChildStdout),
        FilePath(String),
    }

    let mut commands_iter = pipeline.commands.iter().peekable();
    let mut previous_stdout: Option<PrevOutput> = None;

    while let Some(command) = commands_iter.next() {
        let is_last = commands_iter.peek().is_none();

        // Check if this is a built-in command
        let is_builtin = matches!(command.name.as_str(),
            "echo" | "cd" | "pwd" | "ls" | "cat" | "cp" | "mv" | "rm" | "mkdir" |
            "clear" | "exit" | "history" | "help" | "jobs" | "fg" | "bg" | "kill" | "date"
        ) || command.name.ends_with(".sh");

        if is_builtin && !is_last {
            // For built-ins in the middle of a pipeline, capture their output.
            // Special-case `cat` with stdin (no args or single "-") to consume previous stage.
            let output = if command.name == "cat" && (command.args.is_empty() || (command.args.len() == 1 && command.args[0] == "-")) {
                use std::io::Read;
                let mut buf = String::new();
                if let Some(prev) = previous_stdout.take() {
                    match prev {
                        PrevOutput::Pipe(mut r) => { let _ = r.read_to_string(&mut buf); },
                        PrevOutput::FilePath(p) => {
                            if let Ok(mut f) = std::fs::File::open(&p) { let _ = f.read_to_string(&mut buf); }
                        }
                    }
                }
                // Also include any file arguments after stdin marker if provided (rare form)
                if !command.args.is_empty() && command.args[0] == "-" {
                    for filename in command.args.iter().skip(1) {
                        if let Ok(content) = std::fs::read_to_string(filename) { buf.push_str(&content); }
                    }
                }
                buf
            } else {
                // Default: capture builtin output based only on its args
                capture_builtin_output_with_job_table(command, job_table)?
            };
            // Create a temporary file to pass the output to the next command
            let temp_file = format!("/tmp/zero_pipe_{}", std::process::id());
            std::fs::write(&temp_file, output)
                .map_err(|e| format!("Failed to write temp file: {}", e))?;

            // Set up stdin for the next command
            // Tell the next command to read from this temp file
            previous_stdout = Some(PrevOutput::FilePath(temp_file.clone()));

            // Clean up temp file in background
            std::thread::spawn(move || {
                std::thread::sleep(std::time::Duration::from_millis(100));
                let _ = std::fs::remove_file(temp_file);
            });
        } else if is_builtin && is_last {
            // Last command is built-in; if we have previous output, provide it as stdin
            if let Some(prev) = previous_stdout.take() {
                use std::io::Read;
                let mut buf = String::new();
                match prev {
                    PrevOutput::Pipe(mut r) => { let _ = r.read_to_string(&mut buf); },
                    PrevOutput::FilePath(p) => {
                        if let Ok(mut f) = std::fs::File::open(&p) { let _ = f.read_to_string(&mut buf); }
                    }
                }

                // Fast paths for built-in cat consuming piped stdin
                if command.name == "cat" {
                    if command.args.is_empty() || (command.args.len() == 1 && command.args[0] == "-") {
                        print!("{}", buf);
                        crate::utils::line_state::mark_printed(&buf);
                        return Ok(());
                    }
                }

                // General path: write piped data to a temp file and feed to builtin via input redirection
                let temp_in = format!("/tmp/zero_pipe_in_{}_{}", std::process::id(), std::time::SystemTime::now().elapsed().unwrap_or_default().as_millis());
                if let Err(e) = std::fs::write(&temp_in, buf) {
                    return Err(format!("Failed to write temp input file: {}", e));
                }
                let mut new_cmd = crate::shell::parser::Command {
                    name: command.name.clone(),
                    args: command.args.clone(),
                    background: command.background,
                    redirections: command.redirections.clone(),
                };
                new_cmd.redirections.push(Redirection::Input(temp_in.clone()));
                let res = execute_builtin_with_redirections(&new_cmd, job_table);
                // Clean up temp file in background regardless of result
                std::thread::spawn(move || { let _ = std::fs::remove_file(temp_in); });
                return res;
            } else {
                return execute_command_with_job_table(command, job_table);
            }
        } else {
            // External command
            use std::process::{Command, Stdio};
            let mut cmd = Command::new(&command.name);
            cmd.args(&command.args);
            // Put child in its own process group for job control
            unsafe {
                cmd.pre_exec(|| {
                    nix::libc::setpgid(0, 0);
                    Ok(())
                });
            }

            // Set stdin from previous command
            if let Some(prev) = previous_stdout.take() {
                match prev {
                    PrevOutput::Pipe(stdout) => { cmd.stdin(Stdio::from(stdout)); }
                    PrevOutput::FilePath(p) => {
                        cmd.stdin(Stdio::from(
                            std::fs::File::open(&p).map_err(|e| format!("Failed to open temp file {}: {}", p, e))?
                        ));
                    }
                }
            }

            // Set stdout to pipe if not the last command
            if !is_last {
                cmd.stdout(Stdio::piped());
            }

            // Handle redirections
            for redirection in &command.redirections {
                match redirection {
                    Redirection::Input(file) => {
                        cmd.stdin(Stdio::from(
                            std::fs::File::open(file).map_err(|e| format!("Failed to open input file {}: {}", file, e))?
                        ));
                    }
                    Redirection::Output(file) => {
                        cmd.stdout(Stdio::from(
                            std::fs::File::create(file).map_err(|e| format!("Failed to create output file {}: {}", file, e))?
                        ));
                    }
                    Redirection::Append(file) => {
                        cmd.stdout(Stdio::from(
                            OpenOptions::new().create(true).append(true).open(file)
                                .map_err(|e| format!("Failed to open append file {}: {}", file, e))?
                        ));
                    }
                    Redirection::ErrorOutput(file) => {
                        cmd.stderr(Stdio::from(
                            std::fs::File::create(file).map_err(|e| format!("Failed to create stderr output file {}: {}", file, e))?
                        ));
                    }
                    Redirection::ErrorAppend(file) => {
                        cmd.stderr(Stdio::from(
                            OpenOptions::new().create(true).append(true).open(file)
                                .map_err(|e| format!("Failed to open stderr append file {}: {}", file, e))?
                        ));
                    }
                    Redirection::DupStderrToStdout => {
                        // If stdout was set to a file, reuse it for stderr too.
                        // If stdout is piped, we can't duplicate easily via std::process; noop here.
                    }
                }
            }

            let mut child = match cmd.spawn() {
                Ok(c) => c,
                Err(e) => {
                    if e.kind() == std::io::ErrorKind::NotFound {
                        return Err(format!("Command '{}' not found", command.name));
                    }
                    return Err(format!("Failed to spawn command '{}': {}", command.name, e));
                }
            };

            // Store stdout for next command
            if !is_last {
                previous_stdout = child.stdout.take().map(PrevOutput::Pipe);
            }

            // Wait for this command to complete (with stop support for last command)
            use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
            if is_last {
                let pid = child.id() as i32;
                let command_str = format!("{} {}", command.name, command.args.join(" "));
                loop {
                    if CTRL_Z_PRESSED.swap(false, std::sync::atomic::Ordering::SeqCst) {
                        let _ = send_signal_to_job(pid, Signal::SIGSTOP);
                    }
                    if crate::shell::signals::CTRL_C_PRESSED.swap(false, std::sync::atomic::Ordering::SeqCst) {
                        let _ = send_signal_to_job(pid, Signal::SIGINT);
                    }
                    match waitpid(Pid::from_raw(pid), Some(WaitPidFlag::WUNTRACED | WaitPidFlag::WNOHANG)) {
                        Ok(WaitStatus::StillAlive) => { std::thread::sleep(std::time::Duration::from_millis(50)); }
                        Ok(WaitStatus::Exited(_, code)) => { if code == 0 { break; } else { return Err(format!("Command '{}' failed with exit code {:?}", command.name, Some(code as i32))); } }
                        Ok(WaitStatus::Signaled(_, sig, _)) => { return Err(format!("Command '{}' terminated by signal {:?}", command.name, sig)); }
                        Ok(WaitStatus::Stopped(_, _)) => {
                            let id = add_stopped_job(job_table, pid as u32, command_str.trim().to_string());
                            println!("[{}]+  Stopped                 {}", id, command_str.trim());
                            break;
                        }
                        Ok(_) => { std::thread::sleep(std::time::Duration::from_millis(50)); }
                        Err(_) => { let _ = child.wait(); break; }
                    }
                }
            } else {
                let status = child.wait().map_err(|e| format!("Failed to wait for command '{}': {}", command.name, e))?;
                if !status.success() {
                    return Err(format!("Command '{}' in pipeline failed with exit code {:?}", command.name, status.code()));
                }
            }
        }
    }

    Ok(())
}

// pub fn execute_command(command: &ParsedCommand) -> Result<(), String> {
//     let job_table = init_job_table();
//     execute_command_with_job_table(command, &job_table)
// }

pub fn execute_command_with_job_table(command: &ParsedCommand, job_table: &JobTable) -> Result<(), String> {
    let args = &command.args;
    //
    if args.is_empty() && command.name.is_empty() { return Ok(()); }

    let cmd = command.name.clone();

    // Handle redirections for built-in commands via a fork+dup2 to honor flags
    let has_redirections = !command.redirections.is_empty();
    let is_builtin = matches!(cmd.as_str(),
        "echo" | "cd" | "pwd" | "ls" | "cat" | "cp" | "mv" | "rm" | "mkdir" |
        "clear" | "exit" | "history" | "help" | "date" | "jobs" | "fg" | "bg" | "kill"
    ) || cmd.ends_with(".sh");
    if has_redirections && is_builtin {
        return execute_builtin_with_redirections(command, job_table);
    }

    // If this is a built-in requested to run in background, fork and track it as a job
    if command.background {
        if is_builtin {
            return execute_builtin_in_background(command, job_table);
        }
    }

    match cmd.as_str() {
        "echo" => echo::run(args),
        "cd" => cd::run(args),
        "pwd" => pwd::run(args),
        "ls" => ls::run(args),
        "cat" => cat::run(args),
        "cp" => cp::run(args),
        "mv" => mv::run(args),
        "rm" => rm::run(args),
        "mkdir" => mkdir::run(args),
        "clear" => clear::run(args),
        "exit" => exit::run(args),
        "history" => history::run(args),
        "help" => help::run(args),
        "date" => date::run(args),
        "jobs" => jobs_cmd::run(job_table, args),
        "fg" => fg_bg::fg(job_table, args),
        "bg" => fg_bg::bg(job_table, args),
        "kill" => kill::run(job_table, args),

        other if other.ends_with(".sh") => {
            let script_name = other.to_string(); // clone for thread
            if command.background {
                std::thread::spawn(move || {
                    run_file(&script_name).unwrap_or_else(|e| eprintln!("{}", e));
                });
                Ok(())
            } else {
                run_file(&script_name)?;
                Ok(())
            }
        }

        _ => {
            // Try to execute as external command
            if command.background {
                // Handle background external commands
                execute_background_external_command(command, job_table)
            } else {
                execute_external_command_with_job_table(command, job_table)
            }
        }
    }
}

// Removed unused execute_command_with_redirections helper

// Execute a built-in command with redirections applied using dup2. Supports background jobs.
pub fn execute_builtin_with_redirections(command: &ParsedCommand, job_table: &JobTable) -> Result<(), String> {
    use nix::unistd::{fork, ForkResult};
    use std::os::unix::io::AsRawFd;

    // Disallow backgrounding commands that must affect the current shell directly
    match command.name.as_str() {
        "cd" | "exit" => {
            if command.background {
                return Err(format!("{}: cannot run in background", command.name));
            }
        }
        _ => {}
    }

    match unsafe { fork() } {
        Ok(ForkResult::Child) => {
            // Apply redirections in child
            for r in &command.redirections {
                match r {
                    Redirection::Input(file) => {
                        if let Ok(f) = std::fs::File::open(file) {
                            unsafe { let _ = nix::libc::dup2(f.as_raw_fd(), 0); }
                        }
                    }
                    Redirection::Output(file) => {
                        if let Ok(f) = std::fs::File::create(file) {
                            unsafe { let _ = nix::libc::dup2(f.as_raw_fd(), 1); }
                        }
                    }
                    Redirection::Append(file) => {
                        if let Ok(f) = OpenOptions::new().create(true).append(true).open(file) {
                            unsafe { let _ = nix::libc::dup2(f.as_raw_fd(), 1); }
                        }
                    }
                    Redirection::ErrorOutput(file) => {
                        if let Ok(f) = std::fs::File::create(file) {
                            unsafe { let _ = nix::libc::dup2(f.as_raw_fd(), 2); }
                        }
                    }
                    Redirection::ErrorAppend(file) => {
                        if let Ok(f) = OpenOptions::new().create(true).append(true).open(file) {
                            unsafe { let _ = nix::libc::dup2(f.as_raw_fd(), 2); }
                        }
                    }
                    Redirection::DupStderrToStdout => {
                        unsafe { let _ = nix::libc::dup2(1, 2); }
                    }
                }
            }

            // Execute the builtin
            let res = match command.name.as_str() {
                "echo" => echo::run(&command.args),
                "cd" => cd::run(&command.args),
                "pwd" => pwd::run(&command.args),
                "ls" => ls::run(&command.args),
                "cat" => cat::run(&command.args),
                "cp" => cp::run(&command.args),
                "mv" => mv::run(&command.args),
                "rm" => rm::run(&command.args),
                "mkdir" => mkdir::run(&command.args),
                "clear" => clear::run(&command.args),
                "history" => history::run(&command.args),
                "help" => help::run(&command.args),
                "date" => date::run(&command.args),
                "jobs" => jobs_cmd::run(job_table, &command.args),
                "fg" => fg_bg::fg(job_table, &command.args),
                "bg" => fg_bg::bg(job_table, &command.args),
                "kill" => kill::run(job_table, &command.args),
                other if other.ends_with(".sh") => run_file(other),
                _ => Ok(())
            };

            if let Err(e) = res {
                // Print error to stderr in child so redirections capture it
                eprintln!("{}", e);
                unsafe { nix::libc::_exit(1) };
            }
            let code = 0;
            unsafe { nix::libc::_exit(code as i32) };
        }
        Ok(ForkResult::Parent { child }) => {
            if command.background {
                // Register as a job and return
                let pid = child.as_raw() as u32;
                let command_str = format!("{} {}", command.name, command.args.join(" "));
                let mut jobs = job_table.lock().unwrap();
                let job_id = jobs.len() + 1;
                jobs.push(crate::jobs::job::Job::new(job_id, pid, command_str, crate::jobs::state::JobState::Running));
                println!("[{}] {}", job_id, pid);
                Ok(())
            } else {
                // Foreground: wait for completion
                let _ = nix::sys::wait::waitpid(child, None);
                Ok(())
            }
        }
        Err(e) => Err(format!("Failed to fork for builtin with redirections: {}", e)),
    }
}

// Removed unused capture_builtin_output helper

pub fn capture_builtin_output_with_job_table(command: &ParsedCommand, _job_table: &JobTable) -> Result<String, String> {
    // This is a simplified implementation - in a real shell, you'd want to
    // redirect stdout to a pipe and capture it
    let args = &command.args;
    let cmd = command.name.clone();

    match cmd.as_str() {
        "echo" => {
            let input = args.join(" ");
            let trimmed = input.trim_matches('"');
            Ok(format!("{}\n", trimmed))
        },
        "pwd" => {
            Ok(format!("{}\n", env::current_dir()
                .map_err(|e| format!("Failed to get current directory: {}", e))?
                .display()))
        },
        "date" => {
            use chrono::Local;
            let now = Local::now();
            Ok(format!("{}\n", now.format("%a %b %e %H:%M:%S %Z %Y")))
        },
        "ls" => {
            // For now, return a simple directory listing for pipelining
            use std::fs;
            let path = args.get(0).map(|s| s.as_str()).unwrap_or(".");
            match fs::read_dir(path) {
                Ok(entries) => {
                    let mut result = String::new();
                    for entry in entries {
                        if let Ok(entry) = entry {
                            if let Some(name) = entry.file_name().to_str() {
                                if !name.starts_with('.') || args.contains(&"-a".to_string()) {
                                    result.push_str(name);
                                    result.push('\n');
                                }
                            }
                        }
                    }
                    Ok(result)
                },
                Err(e) => Err(format!("ls: {}", e))
            }
        },
        "cat" => {
            // Implement cat output capture for pipelining
            if args.is_empty() {
                return Ok(String::new());
            }
            let mut result = String::new();
            for filename in args {
                match std::fs::read_to_string(filename) {
                    Ok(content) => {
                        result.push_str(&content);
                        if !content.ends_with('\n') {
                            result.push('\n');
                        }
                    },
                    Err(e) => return Err(format!("cat: {}: {}", filename, e))
                }
            }
            Ok(result)
        },
        "help" => {
            // Implement help output capture for pipelining
            use std::collections::HashMap;
            let mut commands = HashMap::new();
            commands.insert("cd", "Change directory");
            commands.insert("pwd", "Print working directory");
            commands.insert("ls", "List directory contents");
            commands.insert("cat", "Concatenate and print files");
            commands.insert("cp", "Copy files and directories");
            commands.insert("mv", "Move/rename files and directories");
            commands.insert("rm", "Remove files and directories");
            commands.insert("mkdir", "Create directories");
            commands.insert("echo", "Display a line of text");
            commands.insert("clear", "Clear the terminal screen");
            commands.insert("exit", "Exit the shell");
            commands.insert("history", "Show command history");
            commands.insert("jobs", "List background jobs");
            commands.insert("fg", "Bring job to foreground");
            commands.insert("bg", "Send job to background");
            commands.insert("kill", "Send signal to job");
            commands.insert("help", "Show this help message");
            commands.insert("date", "Display current date and time");

            let mut result = "Available commands:\n\n".to_string();
            for (cmd, description) in commands {
                result.push_str(&format!("  {:<12} {}\n", cmd, description));
            }
            result.push_str("\nUse 'command --help' for more information about a specific command.\n");
            result.push_str("Command chaining with ';' and background jobs with '&' are supported.\n");
            Ok(result)
        },
        _ => {
            Err(format!("Built-in command '{}' with redirections not fully implemented", cmd))
        }
    }
}

// pub fn execute_external_command(command: &ParsedCommand) -> Result<(), String> {
//     let job_table = init_job_table();
//     execute_external_command_with_job_table(command, &job_table)
// }

pub fn execute_background_external_command(command: &ParsedCommand, job_table: &JobTable) -> Result<(), String> {
    let mut cmd = Command::new(&command.name);
    cmd.args(&command.args);
    // Put child in its own process group for job control
    unsafe {
        cmd.pre_exec(|| {
            nix::libc::setpgid(0, 0);
            Ok(())
        });
    }
    // Put child in its own process group for job control
    unsafe {
        cmd.pre_exec(|| {
            nix::libc::setpgid(0, 0);
            Ok(())
        });
    }

    // Handle redirections
    for redirection in &command.redirections {
        match redirection {
            Redirection::Input(file) => {
                cmd.stdin(Stdio::from(
                    std::fs::File::open(file).map_err(|e| format!("Failed to open input file {}: {}", file, e))?
                ));
            }
            Redirection::Output(file) => {
                cmd.stdout(Stdio::from(
                    std::fs::File::create(file).map_err(|e| format!("Failed to create output file {}: {}", file, e))?
                ));
            }
            Redirection::Append(file) => {
                cmd.stdout(Stdio::from(
                    OpenOptions::new().create(true).append(true).open(file)
                        .map_err(|e| format!("Failed to open append file {}: {}", file, e))?
                ));
            }
            Redirection::ErrorOutput(file) => {
                cmd.stderr(Stdio::from(
                    std::fs::File::create(file).map_err(|e| format!("Failed to create stderr output file {}: {}", file, e))?
                ));
            }
            Redirection::ErrorAppend(file) => {
                cmd.stderr(Stdio::from(
                    OpenOptions::new().create(true).append(true).open(file)
                        .map_err(|e| format!("Failed to open stderr append file {}: {}", file, e))?
                ));
            }
            Redirection::DupStderrToStdout => {
                // No-op here; if stdout is redirected to a file, POSIX would duplicate.
                // Our limited support handles the common case in the pipeline builder above.
            }
        }
    }

    // Keep stdin attached for background jobs so TTY reads from background
    // process groups receive SIGTTIN and get Stopped, matching audit expectations.
    // If users want to avoid this, they can explicitly redirect stdin.

    // Background job - spawn and add to job table
    let child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            // Map not found into the required friendly error
            if e.kind() == std::io::ErrorKind::NotFound {
                return Err(format!("Command '{}' not found", command.name));
            }
            return Err(format!("Failed to spawn background command '{}': {}", command.name, e));
        }
    };

    let pid = child.id() as u32;
    let command_str = format!("{} {}", command.name, command.args.join(" "));

    // Add to job table
    let mut jobs = job_table.lock().unwrap();
    let job_id = jobs.len() + 1;
    jobs.push(crate::jobs::job::Job::new(job_id, pid, command_str, crate::jobs::state::JobState::Running));

    println!("[{}] {}", job_id, pid);

    // Monitor the background job in a separate thread: detect Stopped/Continued/Exit
    {
        use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
        let job_table = job_table.clone();
        std::thread::spawn(move || {
            let pid_i32 = pid as i32;
            let mut last_stopped = false;
            loop {
                match waitpid(Pid::from_raw(pid_i32), Some(WaitPidFlag::WUNTRACED | WaitPidFlag::WCONTINUED | WaitPidFlag::WNOHANG)) {
                    Ok(WaitStatus::StillAlive) => {
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                    Ok(WaitStatus::Stopped(_, _)) => {
                        // Mark as Stopped once
                        if !last_stopped {
                            let mut jobs = job_table.lock().unwrap();
                            if let Some(pos) = jobs.iter().position(|j| j.pid == pid as u32) {
                                jobs[pos].state = crate::jobs::state::JobState::Stopped;
                                let id = jobs[pos].id;
                                let cmd = jobs[pos].command.clone();
                                println!("[{}]+  Stopped                 {}", id, cmd.trim());
                            }
                            last_stopped = true;
                        }
                        std::thread::sleep(std::time::Duration::from_millis(100));
                    }
                    Ok(WaitStatus::Continued(_)) => {
                        let mut jobs = job_table.lock().unwrap();
                        if let Some(pos) = jobs.iter().position(|j| j.pid == pid as u32) {
                            jobs[pos].state = crate::jobs::state::JobState::Running;
                        }
                        last_stopped = false;
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                    Ok(WaitStatus::Exited(_, _)) | Ok(WaitStatus::Signaled(_, _, _)) => {
                        let mut jobs = job_table.lock().unwrap();
                        if let Some(pos) = jobs.iter().position(|j| j.pid == pid as u32) {
                            jobs.remove(pos);
                        }
                        break;
                    }
                    Ok(_) => {
                        std::thread::sleep(std::time::Duration::from_millis(50));
                    }
                    Err(_) => break,
                }
            }
        });
    }

    Ok(())
}

pub fn execute_external_command_with_job_table(command: &ParsedCommand, job_table: &JobTable) -> Result<(), String> {
    let mut cmd = Command::new(&command.name);
    cmd.args(&command.args);

    // Handle redirections
    for redirection in &command.redirections {
        match redirection {
            Redirection::Input(file) => {
                cmd.stdin(Stdio::from(
                    std::fs::File::open(file).map_err(|e| format!("Failed to open input file {}: {}", file, e))?
                ));
            }
            Redirection::Output(file) => {
                cmd.stdout(Stdio::from(
                    std::fs::File::create(file).map_err(|e| format!("Failed to create output file {}: {}", file, e))?
                ));
            }
            Redirection::Append(file) => {
                cmd.stdout(Stdio::from(
                    OpenOptions::new().create(true).append(true).open(file)
                        .map_err(|e| format!("Failed to open append file {}: {}", file, e))?
                ));
            }
            Redirection::ErrorOutput(file) => {
                cmd.stderr(Stdio::from(
                    std::fs::File::create(file).map_err(|e| format!("Failed to create stderr output file {}: {}", file, e))?
                ));
            }
            Redirection::ErrorAppend(file) => {
                cmd.stderr(Stdio::from(
                    OpenOptions::new().create(true).append(true).open(file)
                        .map_err(|e| format!("Failed to open stderr append file {}: {}", file, e))?
                ));
            }
            Redirection::DupStderrToStdout => {
                // If stdout was set to a file above, duplicate by setting stderr to the same file as well.
                // std::process::Command doesn't expose the current stdout target, so we cannot perfectly duplicate here without re-opening.
                // As a minimal behavior, do nothing.
            }
        }
    }

    // Foreground job - spawn and manage with stop support
    let mut child = match cmd.spawn() {
        Ok(c) => c,
        Err(e) => {
            if e.kind() == std::io::ErrorKind::NotFound {
                return Err(format!("Command '{}' not found", command.name));
            }
            return Err(format!("Failed to execute command '{}': {}", command.name, e));
        }
    };

    let pid = child.id() as i32;
    let command_str = format!("{} {}", command.name, command.args.join(" "));

    loop {
        // If user pressed Ctrl+Z, stop the child
        if CTRL_Z_PRESSED.swap(false, std::sync::atomic::Ordering::SeqCst) {
            let _ = send_signal_to_job(pid, Signal::SIGSTOP);
        }
        if crate::shell::signals::CTRL_C_PRESSED.swap(false, std::sync::atomic::Ordering::SeqCst) {
            let _ = send_signal_to_job(pid, Signal::SIGINT);
        }

        match waitpid(Pid::from_raw(pid), Some(WaitPidFlag::WUNTRACED | WaitPidFlag::WNOHANG)) {
            Ok(WaitStatus::StillAlive) => {
                std::thread::sleep(std::time::Duration::from_millis(50));
                continue;
            }
            Ok(WaitStatus::Exited(_, code)) => {
                return if code == 0 { Ok(()) } else { Err(format!("Command '{}' failed with exit code {:?}", command.name, Some(code as i32))) };
            }
            Ok(WaitStatus::Signaled(_, sig, _)) => {
                return Err(format!("Command '{}' terminated by signal {:?}", command.name, sig));
            }
            Ok(WaitStatus::Stopped(_, _sig)) => {
                // Child stopped; track as job and return to prompt.
                let id = add_stopped_job(job_table, pid as u32, command_str.trim().to_string());
                println!("[{}]+  Stopped                 {}", id, command_str.trim());
                return Ok(());
            }
            Ok(_) => {
                // Other states: continue loop
                std::thread::sleep(std::time::Duration::from_millis(50));
            }
            Err(e) => {
                // Fall back to normal wait if not supported
                let _ = child.wait();
                return Err(format!("waitpid error: {}", e));
            }
        }
    }
}

// Execute a built-in command in the background by forking a child process.
// This gives us a real pid for jobs and allows kill/fg to work.
pub fn execute_builtin_in_background(command: &ParsedCommand, job_table: &JobTable) -> Result<(), String> {
    use nix::unistd::{fork, ForkResult};

    // Disallow backgrounding commands that must affect the current shell
    match command.name.as_str() {
        "cd" | "exit" => {
            return Err(format!("{}: cannot run in background", command.name));
        }
        _ => {}
    }

    // Fork the current process
    match unsafe { fork() } {
        Ok(ForkResult::Child) => {
            // Put child in its own process group for job control
            unsafe { let _ = nix::libc::setpgid(0, 0); }
            // In child: directly execute the builtin and exit
            let res = match command.name.as_str() {
                "echo" => echo::run(&command.args),
                "pwd" => pwd::run(&command.args),
                "ls" => ls::run(&command.args),
                "cat" => cat::run(&command.args),
                "cp" => cp::run(&command.args),
                "mv" => mv::run(&command.args),
                "rm" => rm::run(&command.args),
                "mkdir" => mkdir::run(&command.args),
                "clear" => clear::run(&command.args),
                "history" => history::run(&command.args),
                "help" => help::run(&command.args),
                "date" => date::run(&command.args),
                // job control builtins don't make sense in child here; do nothing
                _ => Ok(())
            };
            let code = if res.is_ok() { 0 } else { 1 };
            // Use _exit to avoid flushing parent buffers twice
            unsafe { nix::libc::_exit(code as i32) };
        }
        Ok(ForkResult::Parent { child }) => {
            // In parent: register the job
            let pid = child.as_raw() as u32;
            let command_str = format!("{} {}", command.name, command.args.join(" "));
            let mut jobs = job_table.lock().unwrap();
            let job_id = jobs.len() + 1;
            jobs.push(crate::jobs::job::Job::new(job_id, pid, command_str, crate::jobs::state::JobState::Running));
            println!("[{}] {}", job_id, pid);
            // Monitor the background built-in for Stopped/Exit
            {
                use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
                let job_table = job_table.clone();
                std::thread::spawn(move || {
                    let pid_i32 = pid as i32;
                    let mut last_stopped = false;
                    loop {
                        match waitpid(Pid::from_raw(pid_i32), Some(WaitPidFlag::WUNTRACED | WaitPidFlag::WCONTINUED | WaitPidFlag::WNOHANG)) {
                            Ok(WaitStatus::StillAlive) => { std::thread::sleep(std::time::Duration::from_millis(100)); }
                            Ok(WaitStatus::Stopped(_, _)) => {
                                if !last_stopped {
                                    let mut jobs = job_table.lock().unwrap();
                                    if let Some(pos) = jobs.iter().position(|j| j.pid == pid as u32) {
                                        jobs[pos].state = crate::jobs::state::JobState::Stopped;
                                        let id = jobs[pos].id;
                                        let cmd = jobs[pos].command.clone();
                                        println!("[{}]+  Stopped                 {}", id, cmd.trim());
                                    }
                                    last_stopped = true;
                                }
                                std::thread::sleep(std::time::Duration::from_millis(100));
                            }
                            Ok(WaitStatus::Continued(_)) => {
                                let mut jobs = job_table.lock().unwrap();
                                if let Some(pos) = jobs.iter().position(|j| j.pid == pid as u32) {
                                    jobs[pos].state = crate::jobs::state::JobState::Running;
                                }
                                last_stopped = false;
                                std::thread::sleep(std::time::Duration::from_millis(50));
                            }
                            Ok(WaitStatus::Exited(_, _)) | Ok(WaitStatus::Signaled(_, _, _)) => {
                                let mut jobs = job_table.lock().unwrap();
                                if let Some(pos) = jobs.iter().position(|j| j.pid == pid as u32) {
                                    jobs.remove(pos);
                                }
                                break;
                            }
                            Ok(_) => { std::thread::sleep(std::time::Duration::from_millis(50)); }
                            Err(_) => break,
                        }
                    }
                });
            }
            Ok(())
        }
        Err(e) => Err(format!("Failed to fork for background job: {}", e)),
    }
}

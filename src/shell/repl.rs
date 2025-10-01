use std::env;
use crate::shell::executor::execute_line_with_job_table;
use crate::shell::completion::ShellCompleter;
use crate::utils::prompt::get_prompt;
use crate::jobs::init_job_table;

use rustyline::Editor;
use crate::utils::line_state::ensure_prompt_on_newline;
use std::io::{self, Write};

pub fn start_repl() {
    let mut rl = Editor::<ShellCompleter, rustyline::history::DefaultHistory>::new().unwrap();
    // Enable auto-completion
    rl.set_helper(Some(ShellCompleter));
    let _completer = ShellCompleter;
    let job_table = init_job_table();

    loop {
        // Ensure the prompt starts on a fresh line if the last output
        // did not end with a newline (e.g., `cat` without trailing \n)
        ensure_prompt_on_newline();
        let prompt = get_prompt();
        match rl.readline(&prompt) {
            Ok(line) => {
                let input = line.trim();
                if !input.is_empty() {
                    let _ = rl.add_history_entry(input);
                    if let Ok(home) = env::var("HOME") {
                        let history_path = format!("{}/.history", home);
                        let _ = rl.save_history(&history_path);
                    }
                    if input == "exit" {
                        if let Err(e) = execute_line_with_job_table(input, &job_table) {
                            eprintln!("\x1b[31m{}\x1b[0m", e); // Red color for errors
                        }
                        // Ensure any buffered output is visible before exiting
                        let _ = io::stdout().flush();
                        let _ = io::stderr().flush();
                        break;
                    } else if let Err(e) = execute_line_with_job_table(input, &job_table) {
                        eprintln!("\x1b[31m{}\x1b[0m", e); // Red color for errors
                        let _ = io::stderr().flush();
                    } else {
                        // Flush output from successfully executed commands
                        let _ = io::stdout().flush();
                    }
                }
            }
            Err(rustyline::error::ReadlineError::Interrupted) => {
                eprintln!("\x1b[33mCTRL-C\x1b[0m"); // Yellow color for CTRL-C
            }
            Err(rustyline::error::ReadlineError::Eof) => {
                break;
            }
            Err(e) => {
                eprintln!("\x1b[31mERROR: {}\x1b[0m", e); // Red color for errors
            }
        }
    }
}

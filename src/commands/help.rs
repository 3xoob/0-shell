use std::collections::HashMap;

pub fn run(args: &[String]) -> Result<(), String> {
    if !args.is_empty() {
        return Err("help: too many arguments".to_string());
    }

    let commands = get_commands();

    println!("Available commands:");
    println!();

    for (cmd, description) in commands {
        println!("  {:<12} {}", cmd, description);
    }

    println!();
    println!("Use 'command --help' for more information about a specific command.");
    println!("Command chaining with ';' and background jobs with '&' are supported.");

    Ok(())
}

fn get_commands() -> HashMap<&'static str, &'static str> {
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

    commands
}

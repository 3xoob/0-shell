use std::fs;
use std::env;

pub fn run(args: &[String]) -> Result<(), String> {
    // Get the history file path (default is ~/.history for rustyline)
    let home = env::var("HOME").map_err(|_| "Could not get HOME environment variable")?;
    let history_path = format!("{}/.history", home);

    // Read the history file
    let contents = match fs::read_to_string(&history_path) {
        Ok(content) => content,
        Err(_) => {
            println!("No command history found.");
            return Ok(());
        }
    };

    // Parse arguments
    let mut show_count = usize::MAX; // Show all by default
    if !args.is_empty() {
        if args[0] == "-n" && args.len() > 1 {
            show_count = args[1].parse().map_err(|_| "Invalid number for -n option")?;
        } else if let Ok(n) = args[0].parse::<usize>() {
            show_count = n;
        }
    }

    // Split into lines and filter out empty ones
    let history_lines: Vec<&str> = contents
        .lines()
        .filter(|line| !line.trim().is_empty())
        .collect();

    if history_lines.is_empty() {
        println!("No command history found.");
        return Ok(());
    }

    // Display history
    let start_index = if history_lines.len() > show_count {
        history_lines.len() - show_count
    } else {
        0
    };

    for (i, line) in history_lines.iter().enumerate().skip(start_index) {
        println!("{:4}  {}", i + 1, line);
    }

    Ok(())
}

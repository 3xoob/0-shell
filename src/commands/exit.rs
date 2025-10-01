use std::io::{self, Write};
use std::process::exit;

pub fn run(args: &[String]) -> Result<(), String> {
    let code = args.get(0).and_then(|s| s.parse::<i32>().ok()).unwrap_or(0);
    print!("Goodbye! Exiting shell with code {}...\n", code); // use print + newline
    io::stdout().flush().expect("Failed to flush stdout");  // ensure flush
    exit(code);
}

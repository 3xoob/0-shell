use std::io::{self, Write};
use crate::utils::line_state::set_ended_newline;

pub fn run(_args: &[String]) -> Result<(), String> {
    // ANSI escape code to clear the screen and move cursor to top-left
    print!("\x1B[2J\x1B[1;1H");
    io::stdout().flush().map_err(|e| format!("Failed to flush stdout: {}", e))?;
    // Ensure REPL does not inject a newline after a clear
    set_ended_newline(true);
    Ok(())
}

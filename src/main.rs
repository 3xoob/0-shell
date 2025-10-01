mod shell;
mod commands;
mod jobs;
mod scripting;
mod utils;

use shell::repl::start_repl;
use shell::signals::setup_signal_handlers;

fn main() {
    setup_signal_handlers();
    println!("Welcome to 0-shell!");
    start_repl();
}

#[allow(dead_code)]
pub fn print_error(msg: &str) {
    eprintln!("\x1b[31m{}\x1b[0m", msg);
}

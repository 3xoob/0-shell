use std::env;

pub fn get_prompt() -> String {
    let current_dir = env::current_dir()
        .map(|p| p.display().to_string())
        .unwrap_or_else(|_| String::from("unknown"));

    let username = env::var("USER")
        .or_else(|_| env::var("USERNAME"))
        .unwrap_or_else(|_| String::from("user"));

    format!("{}@{} $ ", username, current_dir)
}

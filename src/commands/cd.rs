use std::env;

pub fn run(args: &[String]) -> Result<(), String> {
    let target = if args.is_empty() {
        env::var("HOME").map_err(|_| "HOME not set".to_string())?
    } else {
        args[0].clone()
    };

    env::set_current_dir(&target).map_err(|e| format!("cd: {}", e))?;
    Ok(())
}

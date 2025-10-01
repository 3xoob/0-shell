use std::fs;

pub fn run(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("mkdir: missing operand".to_string());
    }

    for dir in args {
        fs::create_dir_all(dir).map_err(|e| format!("mkdir: {}: {}", dir, e))?;
    }
    Ok(())
}

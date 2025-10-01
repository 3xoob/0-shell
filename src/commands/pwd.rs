use std::env;

pub fn run(_args: &[String]) -> Result<(), String> {
    let path = env::current_dir().map_err(|e| e.to_string())?;
    println!("{}", path.display());
    crate::utils::line_state::mark_printed(&format!("{}\n", path.display()));
    Ok(())
}

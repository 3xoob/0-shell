use std::env;
use std::fs;

pub fn run(args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("mv: missing file operands".to_string());
    }

    let src = &args[0];
    let dest = &args[1];

    let cwd = env::current_dir().map_err(|e| format!("mv: {}", e))?;

    let src_path = cwd.join(src);
    if !src_path.exists() {
        return Err(format!("mv: cannot stat '{}': No such file or directory", src));
    }
    let src_canonical = src_path.canonicalize().map_err(|e| format!("mv: {}", e))?;

    let dest_path = cwd.join(dest);
    let dest_canonical = if dest_path.exists() {
        dest_path.canonicalize().map_err(|e| format!("mv: {}", e))?
    } else {
        dest_path
    };

    // If destination is a directory, move source into it
    let final_dest = if dest_canonical.is_dir() {
        dest_canonical.join(src_canonical.file_name().ok_or("mv: invalid source path")?)
    } else {
        dest_canonical
    };

    // Use rename for the move operation
    fs::rename(&src_canonical, &final_dest).map_err(|e| format!("mv: {}", e))?;

    Ok(())
}

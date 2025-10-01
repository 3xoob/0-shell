use std::fs;
use std::path::Path;

pub fn run(args: &[String]) -> Result<(), String> {
    if args.len() < 2 {
        return Err("cp: missing file operands".to_string());
    }

    let src_path = Path::new(&args[0]);
    let dest_path = Path::new(&args[1]);

    // Canonicalize source path
    let src = fs::canonicalize(src_path).map_err(|e| format!("cp: {}: {}", src_path.display(), e))?;

    // Check if source is a directory
    let src_metadata = fs::metadata(&src).map_err(|e| format!("cp: {}: {}", src.display(), e))?;
    let is_src_dir = src_metadata.is_dir();

    // Determine final destination
    let mut final_dest = dest_path.to_path_buf();
    if is_src_dir {
        // For directory copy, create the destination directory
        if !final_dest.exists() {
            fs::create_dir_all(&final_dest).map_err(|e| format!("cp: {}", e))?;
        } else if !final_dest.is_dir() {
            return Err(format!("cp: {}: Not a directory", final_dest.display()));
        }
    } else {
        // For file copy, if destination is an existing directory, append filename
        if final_dest.exists() && final_dest.is_dir() {
            if let Some(filename) = src.file_name() {
                final_dest = final_dest.join(filename);
            } else {
                return Err("cp: invalid source filename".to_string());
            }
        }
    }

    if is_src_dir {
        // Recursive copy
        copy_dir_recursive(&src, &final_dest)?;
    } else {
        // File copy
        fs::copy(&src, &final_dest).map_err(|e| format!("cp: {}: {}", src.display(), e))?;
    }

    Ok(())
}

fn copy_dir_recursive(src: &Path, dest: &Path) -> Result<(), String> {
    for entry in fs::read_dir(src).map_err(|e| format!("cp: {}", e))? {
        let entry = entry.map_err(|e| format!("cp: {}", e))?;
        let file_name = entry.file_name();
        let dest_path = dest.join(&file_name);

        if entry.metadata().map_err(|e| format!("cp: {}", e))?.is_dir() {
            fs::create_dir_all(&dest_path).map_err(|e| format!("cp: {}", e))?;
            copy_dir_recursive(&entry.path(), &dest_path)?;
        } else {
            fs::copy(entry.path(), dest_path).map_err(|e| format!("cp: {}", e))?;
        }
    }
    Ok(())
}

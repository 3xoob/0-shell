use std::fs;

pub fn run(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("rm: missing operand".to_string());
    }

    let mut recursive = false;
    let mut files = vec![];

    for arg in args {
        if arg == "-r" {
            recursive = true;
        } else {
            files.push(arg);
        }
    }

    for file in files {
        let metadata = fs::metadata(file).map_err(|e| format!("rm: {}: {}", file, e))?;
        if metadata.is_dir() {
            if recursive {
                fs::remove_dir_all(file).map_err(|e| format!("rm: {}: {}", file, e))?;
            } else {
                return Err(format!("rm: {}: is a directory", file));
            }
        } else {
            fs::remove_file(file).map_err(|e| format!("rm: {}: {}", file, e))?;
        }
    }
    Ok(())
}

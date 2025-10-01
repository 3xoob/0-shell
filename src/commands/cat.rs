use std::fs;
use std::io::{self, Read, Write};
use crate::utils::line_state::mark_printed;

pub fn run(args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        // Read from stdin
        let mut buffer = String::new();
        io::stdin().read_to_string(&mut buffer).map_err(|e| e.to_string())?;
        print!("{}", buffer);
        mark_printed(&buffer);
        let _ = io::stdout().flush();
        return Ok(());
    }

    for file in args {
        if file == "-" {
            // Read from stdin
            let mut buffer = String::new();
            io::stdin().read_to_string(&mut buffer).map_err(|e| e.to_string())?;
            print!("{}", buffer);
            mark_printed(&buffer);
            let _ = io::stdout().flush();
        } else {
            // Read from file
            let mut f = fs::File::open(file).map_err(|e| format!("cat: {}: {}", file, e))?;
            let mut contents = String::new();
            f.read_to_string(&mut contents).map_err(|e| e.to_string())?;
            print!("{}", contents);
            mark_printed(&contents);
            let _ = io::stdout().flush();
        }
    }
    Ok(())
}

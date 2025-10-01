use std::fs;
use std::os::unix::fs::{MetadataExt, PermissionsExt};
use std::path::Path;
use std::time::SystemTime;
use ansi_term::Colour::{Blue, Cyan, Green, White};
use chrono::{DateTime, Local};
use clap::Parser;
use users::{get_group_by_gid, get_user_by_uid};

#[derive(Parser)]
#[command(name = "ls")]
struct LsArgs {
    /// List in long format
    #[arg(short = 'l')]
    long: bool,

    /// List all entries including those starting with .
    #[arg(short = 'a')]
    all: bool,

    /// Recursively list subdirectories
    #[arg(short = 'R')]
    recursive: bool,

    /// Reverse the order of the sort
    #[arg(short = 'r')]
    reverse: bool,

    /// Sort by modification time
    #[arg(short = 't')]
    time_sort: bool,

    /// Append indicator (one of */=>@|) to entries
    #[arg(short = 'F')]
    classify: bool,

    /// Paths to list (default: current directory)
    paths: Vec<String>,
}

#[derive(Clone)]
struct FileInfo {
    name: String,
    path: String,
    metadata: fs::Metadata,
    is_dir: bool,
    is_symlink: bool,
}

impl FileInfo {
    fn new(path: &Path, name: &str) -> Result<Self, String> {
        let full_path = path.join(name);
        let metadata = fs::metadata(&full_path).map_err(|e| format!("ls: {}", e))?;
        let file_type = metadata.file_type();

        Ok(FileInfo {
            name: name.to_string(),
            path: full_path.to_string_lossy().to_string(),
            metadata,
            is_dir: file_type.is_dir(),
            is_symlink: file_type.is_symlink(),
        })
    }
}

fn format_permissions(mode: u32, is_dir: bool, is_symlink: bool) -> String {
    let mut perms = String::new();
    perms.push(if is_symlink { 'l' } else if is_dir { 'd' } else { '-' });

    let rwx = |m: u32| {
        let r = if m & 4 != 0 { 'r' } else { '-' };
        let w = if m & 2 != 0 { 'w' } else { '-' };
        let x = if m & 1 != 0 { 'x' } else { '-' };
        format!("{}{}{}", r, w, x)
    };

    perms.push_str(&rwx(mode >> 6)); // user
    perms.push_str(&rwx(mode >> 3)); // group
    perms.push_str(&rwx(mode));      // other

    perms
}

fn get_user_name(uid: u32) -> String {
    get_user_by_uid(uid)
        .and_then(|u| u.name().to_str().map(|s| s.to_string()))
        .unwrap_or_else(|| uid.to_string())
}

fn get_group_name(gid: u32) -> String {
    get_group_by_gid(gid)
        .and_then(|g| g.name().to_str().map(|s| s.to_string()))
        .unwrap_or_else(|| gid.to_string())
}

fn get_color(file_info: &FileInfo) -> ansi_term::Colour {
    if file_info.is_dir {
        Blue
    } else if file_info.is_symlink {
        Cyan
    } else if file_info.metadata.permissions().mode() & 0o111 != 0 {
        Green
    } else {
        White
    }
}

fn format_time(mtime: SystemTime) -> String {
    let datetime: DateTime<Local> = mtime.into();
    datetime.format("%b %e %H:%M").to_string()
}

fn calculate_total_blocks(files: &[FileInfo]) -> u64 {
    files.iter().map(|f| f.metadata.blocks()).sum::<u64>() / 2
}

fn sort_files(files: &mut Vec<FileInfo>, time_sort: bool, reverse: bool) {
    files.sort_by(|a, b| {
        let cmp = if time_sort {
            b.metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH)
                .cmp(&a.metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH))
        } else {
            a.name.cmp(&b.name)
        };
        if reverse { cmp.reverse() } else { cmp }
    });
}

fn list_files(dir_path: &Path, all: bool) -> Result<Vec<FileInfo>, String> {
    let mut files = Vec::new();

    for entry in fs::read_dir(dir_path).map_err(|e| format!("ls: {}", e))? {
        let entry = entry.map_err(|e| format!("ls: {}", e))?;
        let name = entry.file_name().to_string_lossy().to_string();

        if !all && name.starts_with('.') {
            continue;
        }

        files.push(FileInfo::new(dir_path, &name)?);
    }

    Ok(files)
}

fn get_classify_char(file: &FileInfo) -> &'static str {
    if file.is_dir {
        "/"
    } else if file.is_symlink {
        "@"
    } else if file.metadata.permissions().mode() & 0o111 != 0 {
        "*"
    } else {
        ""
    }
}

fn display_files(files: &[FileInfo], long: bool, classify: bool, _all: bool) -> Result<(), String> {
    if long {
        let total_blocks = calculate_total_blocks(files);
        println!("total {}", total_blocks);

        for file in files {
            let mode = file.metadata.permissions().mode();
            let perms = format_permissions(mode & 0o777, file.is_dir, file.is_symlink);
            let nlink = file.metadata.nlink();
            let uid = file.metadata.uid();
            let gid = file.metadata.gid();
            let size = file.metadata.len();
            let mtime = file.metadata.modified().unwrap_or(SystemTime::UNIX_EPOCH);
            let time_str = format_time(mtime);
            let user_name = get_user_name(uid);
            let group_name = get_group_name(gid);
            let color = get_color(file);
            let classify_char = if classify { get_classify_char(file) } else { "" };

            println!("{} {:>3} {:>8} {:>8} {:>8} {} {}{}",
                     perms, nlink, user_name, group_name, size, time_str,
                     color.paint(&file.name), classify_char);
        }
    } else {
        for (i, file) in files.iter().enumerate() {
            let color = get_color(file);
            let classify_char = if classify { get_classify_char(file) } else { "" };
            if i > 0 {
                print!("  ");
            }
            print!("{}{}", color.paint(&file.name), classify_char);
        }
        println!();
    }

    Ok(())
}

fn list_directory(dir_path: &Path, args: &LsArgs, first: bool) -> Result<(), String> {
    let mut files = list_files(dir_path, args.all)?;

    // Add . and .. if -a
    if args.all {
        if let Ok(dot) = FileInfo::new(dir_path, ".") {
            files.insert(0, dot);
        }
        if let Ok(dotdot) = FileInfo::new(dir_path, "..") {
            files.insert(0, dotdot);
        }
    }

    sort_files(&mut files, args.time_sort, args.reverse);

    if !first || args.paths.len() > 1 {
        println!("{}:", dir_path.display());
    }

    display_files(&files, args.long, args.classify, args.all)?;

    if args.recursive {
        for file in &files {
            if file.is_dir && file.name != "." && file.name != ".." {
                println!();
                list_directory(Path::new(&file.path), args, false)?;
            }
        }
    }

    Ok(())
}

pub fn run(args: &[String]) -> Result<(), String> {
    let mut clap_args = vec!["ls".to_string()];
    clap_args.extend_from_slice(args);

    let parsed_args = match LsArgs::try_parse_from(&clap_args) {
        Ok(args) => args,
        Err(e) => return Err(e.to_string()),
    };

    let paths = if parsed_args.paths.is_empty() {
        vec![".".to_string()]
    } else {
        parsed_args.paths.clone()
    };

    for (i, path_str) in paths.iter().enumerate() {
        let path = Path::new(path_str);

        if let Ok(metadata) = fs::metadata(path) {
            if metadata.is_dir() {
                if i > 0 {
                    println!();
                }
                list_directory(path, &parsed_args, paths.len() == 1)?;
            } else {
                // Single file
                let file_info = FileInfo::new(path.parent().unwrap_or(Path::new(".")), path_str)?;
                display_files(&[file_info], parsed_args.long, parsed_args.classify, parsed_args.all)?;
            }
        } else {
            return Err(format!("ls: cannot access '{}': No such file or directory", path_str));
        }
    }

    Ok(())
}

use rustyline::completion::{Completer, Pair};
use rustyline::hint::Hinter;
use rustyline::highlight::Highlighter;
use rustyline::validate::Validator;
use rustyline::{Context, Helper};
use std::fs;
use std::path::Path;

#[derive(Clone)]
pub struct ShellCompleter;

impl Helper for ShellCompleter {}
impl Hinter for ShellCompleter {
    type Hint = String;
}
impl Highlighter for ShellCompleter {}
impl Validator for ShellCompleter {}

impl Completer for ShellCompleter {
    type Candidate = Pair;

    fn complete(&self, line: &str, pos: usize, _ctx: &Context<'_>) -> rustyline::Result<(usize, Vec<Pair>)> {
        let line_before_cursor = &line[..pos];

        // Split the line into words
        let words: Vec<&str> = line_before_cursor.split_whitespace().collect();

        if words.is_empty() || (words.len() == 1 && !line_before_cursor.ends_with(' ')) {
            // Complete command names
            self.complete_command(line_before_cursor)
        } else {
            // Complete file/directory names
            self.complete_path(line_before_cursor)
        }
    }
}

impl ShellCompleter {
    fn complete_command(&self, prefix: &str) -> rustyline::Result<(usize, Vec<Pair>)> {
        let commands = [
            "echo", "cd", "pwd", "ls", "cat", "cp", "mv", "rm", "mkdir", "clear", "exit",
            "jobs", "fg", "bg", "kill"
        ];

        let start_pos = if let Some(last_space) = prefix.rfind(' ') {
            last_space + 1
        } else {
            0
        };

        let prefix_to_match = &prefix[start_pos..];
        let candidates: Vec<Pair> = commands
            .iter()
            .filter(|&&cmd| cmd.starts_with(prefix_to_match))
            .map(|&cmd| Pair {
                display: cmd.to_string(),
                replacement: cmd.to_string(),
            })
            .collect();

        Ok((start_pos, candidates))
    }

    fn complete_path(&self, line: &str) -> rustyline::Result<(usize, Vec<Pair>)> {
        // Find the last word being typed
        let words: Vec<&str> = line.split_whitespace().collect();
        let last_word = words.last().copied().unwrap_or("");

        // Find position where the last word starts
        let start_pos = if let Some(pos) = line.rfind(last_word) {
            pos
        } else {
            line.len()
        };

        // Determine the directory to list and the static prefix to preserve
        // Example:
        //  - last_word = "../new_fol" => dir_path = "..", prefix = "new_fol", base_dir_prefix = "../"
        //  - last_word = "src/"       => dir_path = "src/", prefix = "",       base_dir_prefix = "src/"
        let (dir_path, prefix, base_dir_prefix) = if last_word.contains('/') {
            let path = Path::new(last_word);
            if last_word.ends_with('/') {
                // We're completing inside this directory; preserve it as the base of the replacement
                (path.to_path_buf(), String::new(), last_word.to_string())
            } else {
                let parent = path.parent().unwrap_or(Path::new("."));
                let file_prefix = path
                    .file_name()
                    .and_then(|n| n.to_str())
                    .unwrap_or("")
                    .to_string();
                let parent_str = parent.to_string_lossy();
                let base = if parent_str == "." { String::new() } else { format!("{}/", parent_str) };
                (parent.to_path_buf(), file_prefix, base)
            }
        } else {
            (Path::new(".").to_path_buf(), last_word.to_string(), String::new())
        };

        // Read directory contents
        let candidates = match fs::read_dir(&dir_path) {
            Ok(entries) => {
                entries
                    .filter_map(|entry| entry.ok())
                    .filter_map(|entry| {
                        let name = entry.file_name().to_str()?.to_string();
                        if name.starts_with(&prefix) {
                            let is_dir = entry.file_type().ok()?.is_dir();
                            let display_name = if is_dir {
                                format!("{}/", name)
                            } else {
                                name.clone()
                            };

                            Some(Pair {
                                display: display_name,
                                // Preserve any directory prefix already typed by the user
                                replacement: if is_dir { format!("{}{}{}", base_dir_prefix, name, "/") } else { format!("{}{}", base_dir_prefix, name) },
                            })
                        } else {
                            None
                        }
                    })
                    .collect()
            }
            Err(_) => Vec::new(),
        };

        Ok((start_pos, candidates))
    }
}

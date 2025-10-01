use std::collections::HashMap;
use std::env;

#[derive(Default, Clone)]
pub struct ScriptEnv {
    pub vars: HashMap<String, String>,
    pub funcs: HashMap<String, String>,
}

impl ScriptEnv {
    pub fn expand(&self, input: &str) -> String {
        let mut result = String::new();
        let mut i = 0;
        let chars_vec: Vec<char> = input.chars().collect();

        while i < chars_vec.len() {
            let c = chars_vec[i];

            if c == '$' && i + 1 < chars_vec.len() {
                // Check for command substitution $(...)
                if chars_vec[i + 1] == '(' {
                    // Find the closing parenthesis
                    let mut paren_count = 1;
                    let mut end_pos = i + 2;
                    while end_pos < chars_vec.len() && paren_count > 0 {
                        if chars_vec[end_pos] == '(' {
                            paren_count += 1;
                        } else if chars_vec[end_pos] == ')' {
                            paren_count -= 1;
                        }
                        end_pos += 1;
                    }

                    if paren_count == 0 {
                        // Extract the command inside $(...)
                        let command = &input[i + 2..end_pos - 1];

                        // Execute the command and capture its output
                        match self.execute_command_for_substitution(command) {
                            Ok(output) => {
                                // Trim whitespace and append
                                result.push_str(output.trim());
                                i = end_pos;
                                continue;
                            }
                            Err(_) => {
                                // If command fails, keep the original $(...)
                                result.push_str(&input[i..end_pos]);
                                i = end_pos;
                                continue;
                            }
                        }
                    }
                }

                // Handle regular variable expansion
                let mut var_name = String::new();
                let mut j = i + 1;
                while j < chars_vec.len() && (chars_vec[j].is_alphanumeric() || chars_vec[j] == '_') {
                    var_name.push(chars_vec[j]);
                    j += 1;
                }

                if !var_name.is_empty() {
                    if let Some(val) = self.vars.get(&var_name) {
                        result.push_str(val);
                    } else if let Ok(val) = env::var(&var_name) {
                        result.push_str(&val);
                    } else {
                        result.push_str(&format!("${}", var_name)); // Keep unresolved variables as-is
                    }
                    i = j;
                    continue;
                }
            }

            result.push(c);
            i += 1;
        }

        result
    }

    fn execute_command_for_substitution(&self, command: &str) -> Result<String, String> {
        // Minimal built-in support for $(...) without invoking external shells.
        // Extend this match as needed to support more substitutions.
        let trimmed = command.trim();

        match trimmed {
            // $(pwd)
            "pwd" => Ok(
                env::current_dir()
                    .map_err(|e| format!("pwd: {}", e))?
                    .display()
                    .to_string(),
            ),
            // Unsupported substitution: return an error so the caller keeps the original text
            _ => Err("unsupported command substitution".to_string()),
        }
    }


}

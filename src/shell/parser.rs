#[allow(dead_code)]
#[derive(Debug, Clone)]
pub enum Redirection {
    // stdin/stdout
    Input(String),           // < file
    Output(String),          // > file or 1>file
    Append(String),          // >> file or 1>>file
    // stderr
    ErrorOutput(String),     // 2>file
    ErrorAppend(String),     // 2>>file
    // Duplication (limited support)
    DupStderrToStdout,       // 2>&1
}

#[allow(dead_code)]
#[derive(Debug)]
pub struct Command {
    pub name: String,
    pub args: Vec<String>,
    pub background: bool,
    pub redirections: Vec<Redirection>,
}

#[allow(dead_code)]
#[derive(Debug)]
pub struct Pipeline {
    pub commands: Vec<Command>,
}

#[allow(dead_code)]
#[derive(Debug)]
pub struct CommandLine {
    pub pipelines: Vec<Pipeline>,
}

#[allow(dead_code)]
pub fn parse_line(input: &str) -> CommandLine {
    let pipeline_strings: Vec<&str> = input.split(';').map(|s| s.trim()).collect();
    let mut pipelines = Vec::new();

    for pipe_str in pipeline_strings {
        if !pipe_str.is_empty() {
            pipelines.push(parse_pipeline(pipe_str));
        }
    }

    CommandLine { pipelines }
}

#[allow(dead_code)]
pub fn parse_pipeline(input: &str) -> Pipeline {
    let command_strings: Vec<&str> = input.split('|').map(|s| s.trim()).collect();
    let mut commands = Vec::new();

    for cmd_str in command_strings {
        if !cmd_str.is_empty() {
            commands.push(parse(cmd_str));
        }
    }

    Pipeline { commands }
}

#[allow(dead_code)]
pub fn parse(input: &str) -> Command {
    let mut tokens: Vec<String> = input.split_whitespace().map(|s| s.to_string()).collect();
    let mut redirections: Vec<Redirection> = Vec::new();

    // Remove background flag if present
    let background = tokens.last().map(|t| t == "&").unwrap_or(false);
    if background { tokens.pop(); }

    // Helper to parse an inline redirection like "2>file" or ">>file"
    fn parse_inline_redir(tok: &str) -> Option<Redirection> {
        // 2>&1
        if tok == "2>&1" { return Some(Redirection::DupStderrToStdout); }

        // Match patterns: [fd](>>|>)[target]
        let mut fd: Option<u8> = None;
        let mut rest = tok;
        if let Some(first) = tok.chars().next() {
            if first.is_ascii_digit() {
                fd = first.to_digit(10).map(|d| d as u8);
                rest = &tok[1..];
            }
        }

        if let Some(stripped) = rest.strip_prefix(">>") {
            if stripped.is_empty() { return None; }
            let file = stripped.to_string();
            return Some(match fd.unwrap_or(1) {
                2 => Redirection::ErrorAppend(file),
                _ => Redirection::Append(file),
            });
        }
        if let Some(stripped) = rest.strip_prefix(">") {
            if stripped.is_empty() { return None; }
            let file = stripped.to_string();
            return Some(match fd.unwrap_or(1) {
                2 => Redirection::ErrorOutput(file),
                _ => Redirection::Output(file),
            });
        }
        if let Some(stripped) = rest.strip_prefix("<") {
            if stripped.is_empty() { return None; }
            let file = stripped.to_string();
            return Some(Redirection::Input(file));
        }
        None
    }

    // Parse redirections including inline forms and spaced operators
    let mut i = 0;
    while i < tokens.len() {
        let t = tokens[i].clone();
        if let Some(r) = parse_inline_redir(&t) {
            redirections.push(r);
            tokens.remove(i);
            continue;
        }
        match t.as_str() {
            // Spaced operators
            "<" | ">" | ">>" | "1>" | "1>>" | "2>" | "2>>" => {
                if i + 1 < tokens.len() {
                    let target = tokens[i + 1].clone();
                    let r = match t.as_str() {
                        "<" => Redirection::Input(target),
                        ">>" => Redirection::Append(target),
                        ">" | "1>" => Redirection::Output(target),
                        "1>>" => Redirection::Append(target),
                        "2>" => Redirection::ErrorOutput(target),
                        "2>>" => Redirection::ErrorAppend(target),
                        _ => unreachable!(),
                    };
                    redirections.push(r);
                    tokens.remove(i + 1);
                    tokens.remove(i);
                    continue;
                }
            }
            _ => {}
        }
        i += 1;
    }

    let name = tokens.get(0).cloned().unwrap_or_default();
    let args = if tokens.len() > 1 { tokens[1..].to_vec() } else { vec![] };

    Command { name, args, background, redirections }
}

#[allow(dead_code)]
pub fn is_variable_assignment(input: &str) -> Option<(String, String)> {
    let trimmed = input.trim();
    if let Some(eq_pos) = trimmed.find('=') {
        let var_name = trimmed[..eq_pos].trim();
        let var_value = trimmed[eq_pos + 1..].trim().trim_matches('"');
        // Check if variable name is valid (starts with letter/underscore, contains alphanumeric/underscore)
        if !var_name.is_empty() &&
           var_name.chars().next().unwrap().is_alphabetic() &&
           var_name.chars().all(|c| c.is_alphanumeric() || c == '_') {
            return Some((var_name.to_string(), var_value.to_string()));
        }
    }
    None
}

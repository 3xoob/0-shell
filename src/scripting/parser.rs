use crate::scripting::envvars::ScriptEnv;

pub enum ScriptStmt {
    Command(String),
    ForLoop { init: String, cond: String, incr: String, body: Vec<String> },
    IfBlock { cond: String, then_body: Vec<String>, else_body: Vec<String> },
    Function { name: String, body: Vec<String> },
}

pub fn parse_script(script: &str, _env: &mut ScriptEnv) -> Vec<ScriptStmt> {
    let lines = script.lines().map(|l| l.trim()).collect::<Vec<_>>();
    let mut stmts = Vec::new();
    let mut i = 0;

    while i < lines.len() {
        let line = lines[i];

        // Function definition
        if line.ends_with(")") && line.contains("() {") {
            let name = line.split("()").next().unwrap().trim().to_string();
            let mut body = Vec::new();
            i += 1;
            while i < lines.len() && lines[i] != "}" {
                body.push(lines[i].to_string());
                i += 1;
            }
            stmts.push(ScriptStmt::Function { name, body });
        }
        // For loop
        else if line.starts_with("for ") && line.contains("do") {
            let inside = line
                .trim_start_matches("for")
                .trim()
                .trim_start_matches("((")
                .trim_end_matches(")) do");
            let parts: Vec<&str> = inside.split(';').collect();
            let (init, cond, incr) = (parts[0].to_string(), parts[1].to_string(), parts[2].to_string());
            let mut body = Vec::new();
            i += 1;
            while i < lines.len() && lines[i] != "done" {
                body.push(lines[i].to_string());
                i += 1;
            }
            stmts.push(ScriptStmt::ForLoop { init, cond, incr, body });
        }
        // If block
        else if line.starts_with("if ") {
            let cond = line.trim_start_matches("if").trim().trim_end_matches(';').to_string();
            let mut then_body = Vec::new();
            let mut else_body = Vec::new();
            let mut in_else = false;
            i += 1;
            while i < lines.len() && lines[i] != "fi" {
                if lines[i].starts_with("else") {
                    in_else = true;
                } else if in_else {
                    else_body.push(lines[i].to_string());
                } else {
                    then_body.push(lines[i].to_string());
                }
                i += 1;
            }
            stmts.push(ScriptStmt::IfBlock { cond, then_body, else_body });
        }
        // Plain command
        else if !line.is_empty() && !line.starts_with('#') {
            stmts.push(ScriptStmt::Command(line.to_string()));
        }

        i += 1;
    }

    stmts
}

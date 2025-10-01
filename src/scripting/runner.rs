use crate::scripting::parser::{parse_script, ScriptStmt};
use crate::scripting::envvars::ScriptEnv;
use crate::shell::executor::execute_line;
use std::fs;

pub fn run_file(path: &str) -> Result<(), String> {
    let content = fs::read_to_string(path)
        .map_err(|e| format!("script: cannot read {}: {}", path, e))?;
    let mut env = ScriptEnv::default();
    run_content(&content, &mut env)
}

pub fn run_content(content: &str, env: &mut ScriptEnv) -> Result<(), String> {
    let stmts = parse_script(content, env);
    for stmt in stmts {
        execute_stmt(stmt, env)?;
    }
    Ok(())
}

fn execute_stmt(stmt: ScriptStmt, env: &mut ScriptEnv) -> Result<(), String> {
    match stmt {
        ScriptStmt::Command(cmd) => {
            let expanded = env.expand(&cmd);
            if env.funcs.contains_key(&expanded) {
                // function call
                let func_body = env.funcs.get(&expanded).unwrap().clone();
                run_content(&func_body, env)?;
            } else {
                execute_line(&expanded)?;
            }
        }

        ScriptStmt::Function { name, body } => {
            env.funcs.insert(name, body.join("\n"));
        }

        ScriptStmt::ForLoop { init, cond, incr, body } => {
            // initialize loop variable
            execute_line(&init)?; 

            // extract loop variable name from init (assumes `i=0` style)
            let var_name = init.split('=').next().unwrap().trim().to_string();

            while eval_condition(&cond, env)? {
                for line in &body {
                    let expanded = env.expand(line);
                    execute_line(&expanded)?;
                }

                // handle increment expression
                let current_val = env.vars.get(&var_name)
                    .unwrap_or(&"0".to_string())
                    .parse::<i32>()
                    .unwrap_or(0);
                let new_val = apply_increment(&incr, &var_name, current_val);
                env.vars.insert(var_name.clone(), new_val.to_string());
            }
        }

        ScriptStmt::IfBlock { cond, then_body, else_body } => {
            if eval_condition(&cond, env)? {
                for line in &then_body {
                    let expanded = env.expand(line);
                    execute_line(&expanded)?;
                }
            } else {
                for line in &else_body {
                    let expanded = env.expand(line);
                    execute_line(&expanded)?;
                }
            }
        }
    }
    Ok(())
}

/// A very basic condition evaluator: supports numeric comparisons like i < 5, i == 10
fn eval_condition(cond: &str, env: &ScriptEnv) -> Result<bool, String> {
    let expanded = env.expand(cond);
    let tokens: Vec<&str> = expanded.split_whitespace().collect();
    if tokens.len() != 3 {
        return Err(format!("Invalid condition: {}", cond));
    }
    let left = tokens[0].parse::<i32>().unwrap_or(0);
    let op = tokens[1];
    let right = tokens[2].parse::<i32>().unwrap_or(0);

    Ok(match op {
        "<" => left < right,
        ">" => left > right,
        "==" => left == right,
        "!=" => left != right,
        "<=" => left <= right,
        ">=" => left >= right,
        _ => false,
    })
}

fn apply_increment(expr: &str, _var: &str, val: i32) -> i32 {
    if expr.contains("++") {
        val + 1
    } else if expr.contains("--") {
        val - 1
    } else if expr.contains("+=") {
        let parts: Vec<&str> = expr.split("+=").collect();
        val + parts[1].trim().parse::<i32>().unwrap_or(1)
    } else if expr.contains("-=") {
        let parts: Vec<&str> = expr.split("-=").collect();
        val - parts[1].trim().parse::<i32>().unwrap_or(1)
    } else {
        val
    }
}

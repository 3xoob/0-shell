pub fn run(args: &[String]) -> Result<(), String> {
    let input = args.join(" ");
    let trimmed = input.trim_matches('"');
    println!("{}", trimmed);
    crate::utils::line_state::mark_printed(&format!("{}\n", trimmed));
    Ok(())
}

use std::sync::atomic::{AtomicBool, Ordering};

// Tracks whether the last printed output ended with a newline.
static LAST_ENDED_NEWLINE: AtomicBool = AtomicBool::new(true);

pub fn set_ended_newline(val: bool) {
    LAST_ENDED_NEWLINE.store(val, Ordering::SeqCst);
}

pub fn ended_newline() -> bool {
    LAST_ENDED_NEWLINE.load(Ordering::SeqCst)
}

pub fn mark_printed(s: &str) {
    set_ended_newline(s.ends_with('\n'));
}

// If the last output didn't end with a newline, add one now
pub fn ensure_prompt_on_newline() {
    if !ended_newline() {
        println!();
        set_ended_newline(true);
    }
}


use nix::sys::signal;
use nix::errno::Errno;
use nix::unistd::Pid;
use std::sync::atomic::{AtomicBool, Ordering};

pub static CTRL_C_PRESSED: AtomicBool = AtomicBool::new(false);
pub static CTRL_Z_PRESSED: AtomicBool = AtomicBool::new(false);

extern "C" fn handle_sigint(_: i32) {
    CTRL_C_PRESSED.store(true, Ordering::SeqCst);
}

extern "C" fn handle_sigtstp(_: i32) {
    CTRL_Z_PRESSED.store(true, Ordering::SeqCst);
}

pub fn setup_signal_handlers() {
    unsafe {
        let sigint_action = signal::SigAction::new(
            signal::SigHandler::Handler(handle_sigint),
            signal::SaFlags::empty(),
            signal::SigSet::empty(),
        );
        signal::sigaction(signal::SIGINT, &sigint_action).unwrap();

        let sigtstp_action = signal::SigAction::new(
            signal::SigHandler::Handler(handle_sigtstp),
            signal::SaFlags::empty(),
            signal::SigSet::empty(),
        );
        signal::sigaction(signal::SIGTSTP, &sigtstp_action).unwrap();
    }
}

pub fn send_signal_to_job(pid: i32, sig: signal::Signal) -> Result<(), Errno> {
    match signal::kill(Pid::from_raw(-pid), sig) {
        Ok(_) => Ok(()),
        Err(Errno::ESRCH) => signal::kill(Pid::from_raw(pid), sig),
        Err(err) => Err(err),
    }
}

use nix::sys::signal::Signal;
use nix::unistd::Pid;
use nix::sys::wait::{waitpid, WaitPidFlag, WaitStatus};
use crate::shell::signals::{CTRL_Z_PRESSED, send_signal_to_job};

use crate::jobs::{JobTable, state::JobState};

pub fn fg(job_table: &JobTable, args: &[String]) -> Result<(), String> {
    let mut jobs = job_table.lock().unwrap();

    // Resolve target job
    let target_id: Option<usize> = if args.is_empty() {
        jobs.last().map(|j| j.id) // default to most recent job
    } else {
        let arg = &args[0];
        if arg.starts_with('%') {
            arg[1..].parse::<usize>().ok()
        } else if let Ok(id) = arg.parse::<usize>() {
            Some(id)
        } else if let Ok(pid) = arg.parse::<u32>() {
            jobs.iter().find(|j| j.pid == pid).map(|j| j.id)
        } else {
            None
        }
    };

    let id = target_id.ok_or_else(|| "fg: no such job".to_string())?;
    if let Some(pos) = jobs.iter().position(|j| j.id == id) {
        let job = jobs[pos].clone();
        println!("{}", job.command);
        jobs[pos].state = JobState::Running;
        send_signal_to_job(job.pid as i32, Signal::SIGCONT).map_err(|e| format!("fg: {}", e))?;
        drop(jobs); // unlock before waiting
        // Wait with stop support
        loop {
            if CTRL_Z_PRESSED.swap(false, std::sync::atomic::Ordering::SeqCst) {
                let _ = send_signal_to_job(job.pid as i32, Signal::SIGSTOP);
            }
            match waitpid(Pid::from_raw(job.pid as i32), Some(WaitPidFlag::WUNTRACED | WaitPidFlag::WNOHANG)) {
                Ok(WaitStatus::StillAlive) => { std::thread::sleep(std::time::Duration::from_millis(50)); }
                Ok(WaitStatus::Stopped(_, _)) => {
                    let mut jobs2 = job_table.lock().unwrap();
                    if let Some(p) = jobs2.iter_mut().position(|j| j.id == id) {
                        jobs2[p].state = JobState::Stopped;
                        println!("[{}]+  Stopped                 {}", id, jobs2[p].command);
                    }
                    break Ok(());
                }
                Ok(WaitStatus::Exited(_, _)) | Ok(WaitStatus::Signaled(_, _, _)) => {
                    // After it finishes, remove from table
                    let mut jobs2 = job_table.lock().unwrap();
                    if let Some(p) = jobs2.iter().position(|j| j.id == id) {
                        jobs2.remove(p);
                    }
                    break Ok(());
                }
                Ok(_) => { std::thread::sleep(std::time::Duration::from_millis(50)); }
                Err(_) => { break Ok(()); }
            }
        }
    } else {
        Err("fg: no such job".into())
    }
}

pub fn bg(job_table: &JobTable, args: &[String]) -> Result<(), String> {
    let mut jobs = job_table.lock().unwrap();

    // Resolve target job
    let target_id: Option<usize> = if args.is_empty() {
        jobs.last().map(|j| j.id)
    } else {
        let arg = &args[0];
        if arg.starts_with('%') {
            arg[1..].parse::<usize>().ok()
        } else if let Ok(id) = arg.parse::<usize>() {
            Some(id)
        } else if let Ok(pid) = arg.parse::<u32>() {
            jobs.iter().find(|j| j.pid == pid).map(|j| j.id)
        } else { None }
    };

    let id = target_id.ok_or_else(|| "bg: no such job".to_string())?;
    if let Some(job) = jobs.iter_mut().find(|j| j.id == id) {
        println!("[{}]+ {} &", job.id, job.command);
        job.state = JobState::Running;
        send_signal_to_job(job.pid as i32, Signal::SIGCONT).map_err(|e| format!("bg: {}", e))?;
        Ok(())
    } else {
        Err("bg: no such job".into())
    }
}

use nix::sys::signal::Signal;
use nix::errno::Errno;

use crate::jobs::JobTable;
use crate::shell::signals::send_signal_to_job;

pub fn run(job_table: &JobTable, args: &[String]) -> Result<(), String> {
    if args.is_empty() {
        return Err("kill: job id or %job or pid required".into());
    }

    let target = &args[0];
    let mut jobs = job_table.lock().unwrap();

    // Resolve target to a pid and job index (if tracked)
    let mut pid_to_kill: Option<i32> = None;
    let mut job_pos: Option<usize> = None;

    if target.starts_with('%') {
        // %job-id
        if let Ok(id) = target[1..].parse::<usize>() {
            if let Some(pos) = jobs.iter().position(|j| j.id == id) {
                pid_to_kill = Some(jobs[pos].pid as i32);
                job_pos = Some(pos);
            }
        } else {
            return Err("kill: invalid job id".into());
        }
    } else if let Ok(id) = target.parse::<usize>() {
        // Could be a job id or a pid
        if let Some(pos) = jobs.iter().position(|j| j.id == id) {
            pid_to_kill = Some(jobs[pos].pid as i32);
            job_pos = Some(pos);
        } else {
            // Treat as pid
            pid_to_kill = Some(id as i32);
            job_pos = jobs.iter().position(|j| j.pid == id as u32);
        }
    } else {
        return Err("kill: invalid argument".into());
    }

    let pid = pid_to_kill.ok_or_else(|| "kill: no such job".to_string())?;
    // Send to process group; if it's already gone (ESRCH) but we tracked it, treat as terminated
    let kill_res = send_signal_to_job(pid, Signal::SIGKILL);
    if let Err(e) = kill_res {
        // If we had a tracked job and the process is already gone, still print and remove it
        if job_pos.is_none() || e != Errno::ESRCH {
            return Err(format!("kill: {}", e));
        }
    }

    if let Some(pos) = job_pos {
        let job = &jobs[pos];
        println!("[{}]   Terminated              {}", job.id, job.command);
        jobs.remove(pos);
    }

    Ok(())
}

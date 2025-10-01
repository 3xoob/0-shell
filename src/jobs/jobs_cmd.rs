use crate::jobs::{JobTable, state::JobState};
use nix::libc;
use nix::errno::Errno;

pub fn run(job_table: &JobTable, args: &[String]) -> Result<(), String> {
    let mut jobs = job_table.lock().unwrap();

    // Drop entries for background jobs that have already exited
    fn pid_alive(pid: u32) -> bool {
        unsafe {
            if libc::kill(pid as i32, 0) == 0 { return true; }
            Errno::last() == Errno::EPERM
        }
    }
    jobs.retain(|j| j.state == JobState::Stopped || pid_alive(j.pid));

    let show_pids = args.iter().any(|a| a == "-p");
    let long = args.iter().any(|a| a == "-l");
    let only_running = args.iter().any(|a| a == "-r");
    let only_stopped = args.iter().any(|a| a == "-s");

    // Determine + and - markers based on recency
    let len = jobs.len();

    for (idx, job) in jobs.iter().enumerate() {
        let state_str = match job.state {
            JobState::Running => "Running",
            JobState::Stopped => "Stopped",
            JobState::Done => "Done",
        };

        if only_running && job.state != JobState::Running { continue; }
        if only_stopped && job.state != JobState::Stopped { continue; }

        // Current job markers similar to typical shells: most recent '+' and previous '-'
        let marker = if idx + 1 == len { '+' } else if idx + 2 == len { '-' } else { ' ' };

        if show_pids {
            println!("{}", job.pid);
            continue;
        }

        // Append ampersand for running jobs to match audit examples
        let amp = if job.state == JobState::Running { " &" } else { "" };

        if long {
            // Example: [1]+ 13612 Running                 command &
            println!(
                "[{}]{} {:<5} {:<22} {}{}",
                job.id,
                marker,
                job.pid,
                state_str,
                job.command,
                amp
            );
        } else {
            // Example: [1]+  Running                 command &
            println!(
                "[{}]{}  {:<22} {}{}",
                job.id,
                marker,
                state_str,
                job.command,
                amp
            );
        }
    }
    Ok(())
}

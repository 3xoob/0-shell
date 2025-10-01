pub mod job;
pub mod state;
pub mod fg_bg;
pub mod kill;
pub mod jobs_cmd;

use std::sync::{Arc, Mutex};
use job::Job;
use crate::jobs::state::JobState;

pub type JobTable = Arc<Mutex<Vec<Job>>>;

pub fn init_job_table() -> JobTable {
    Arc::new(Mutex::new(Vec::new()))
}

pub fn add_stopped_job(job_table: &JobTable, pid: u32, command: String) -> usize {
    let mut jobs = job_table.lock().unwrap();
    let job_id = jobs.len() + 1;
    jobs.push(Job::new(job_id, pid, command, JobState::Stopped));
    job_id
}

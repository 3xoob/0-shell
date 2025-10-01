use crate::jobs::state::JobState;

#[derive(Debug, Clone)]
pub struct Job {
    pub id: usize,
    pub pid: u32,
    pub command: String,
    pub state: JobState,
}

impl Job {
    pub fn new(id: usize, pid: u32, command: String, state: JobState) -> Self {
        Job { id, pid, command, state }
    }
}

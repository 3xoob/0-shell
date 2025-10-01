#[derive(Debug, Clone, PartialEq)]
pub enum JobState {
    Running,
    #[allow(dead_code)]
    Stopped,
    #[allow(dead_code)]
    Done,
}

use super::InterviewStatus;

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum InterviewError {
    #[error("an interview belongs to an application")]
    NoApplication,
    #[error("duration must be between {min} and {max} minutes")]
    InvalidDuration { min: i32, max: i32 },
    #[error("at most {max} interviewers, each a non-empty name of at most {max_len} characters")]
    InvalidInterviewers { max: usize, max_len: usize },
    #[error("{field} must be at most {max} characters")]
    FieldTooLong { field: &'static str, max: usize },
    #[error("a {} interview can't be changed", .0.as_str())]
    NotScheduled(InterviewStatus),
    #[error("a cancelled interview has no outcome")]
    Cancelled,
}

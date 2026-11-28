#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum JobError {
    #[error("title must not be empty")]
    EmptyTitle,
    #[error("title must be at most {max} characters")]
    TitleTooLong { max: usize },
    #[error("a job needs a client")]
    NoClient,
    #[error("at most {max} skills of at most {max_len} characters each")]
    InvalidSkills { max: usize, max_len: usize },
    #[error("salary must be between 0 and {max}")]
    InvalidSalary { max: i64 },
    #[error("the salary band's minimum must not exceed its maximum")]
    InvertedSalaryBand,
    #[error("{field} must be at most {max} characters")]
    FieldTooLong { field: &'static str, max: usize },
}

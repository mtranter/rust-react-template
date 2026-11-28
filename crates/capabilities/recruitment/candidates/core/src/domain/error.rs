#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CandidateError {
    #[error("name must not be empty")]
    EmptyName,
    #[error("name must be at most {max} characters")]
    NameTooLong { max: usize },
    #[error("email must look like an address and be at most {max} characters")]
    InvalidEmail { max: usize },
    #[error("at most {max} skills, each 1 to {max_len} characters")]
    InvalidSkills { max: usize, max_len: usize },
    #[error("location must be at most {max} characters")]
    LocationTooLong { max: usize },
    #[error("salary expectation must be between 0 and {max}")]
    InvalidSalary { max: i64 },
    #[error("notes must be at most {max} characters")]
    NotesTooLong { max: usize },
}

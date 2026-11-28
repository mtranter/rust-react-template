use crate::domain::CandidateError;
use app_error::AppError;

impl From<CandidateError> for AppError {
    fn from(err: CandidateError) -> Self {
        // Exhaustive on purpose: a new domain error must choose its mapping.
        let field = match err {
            CandidateError::EmptyName | CandidateError::NameTooLong { .. } => "name",
            CandidateError::InvalidEmail { .. } => "email",
            CandidateError::InvalidSkills { .. } => "skills",
            CandidateError::LocationTooLong { .. } => "location",
            CandidateError::InvalidSalary { .. } => "salaryExpectation",
            CandidateError::NotesTooLong { .. } => "notes",
        };
        AppError::invalid_field(field, err.to_string())
    }
}

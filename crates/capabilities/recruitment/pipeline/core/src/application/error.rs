use crate::domain::ApplicationError;
use app_error::AppError;

impl From<ApplicationError> for AppError {
    fn from(err: ApplicationError) -> Self {
        let message = err.to_string();
        // Exhaustive on purpose: a new domain error must choose its mapping.
        match err {
            ApplicationError::NoCandidate => AppError::invalid_field("candidateId", message),
            ApplicationError::NoJob => AppError::invalid_field("jobId", message),
            ApplicationError::SalaryRequired { .. } | ApplicationError::InvalidSalary => {
                AppError::invalid_field("salary", message)
            }
            ApplicationError::AlreadyAt { .. } | ApplicationError::AlreadyPlaced => {
                AppError::invalid_field("stage", message)
            }
        }
    }
}

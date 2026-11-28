use crate::domain::JobError;
use app_error::AppError;

impl From<JobError> for AppError {
    fn from(err: JobError) -> Self {
        let message = err.to_string();
        // Exhaustive on purpose: a new domain error must choose its mapping.
        match err {
            JobError::EmptyTitle | JobError::TitleTooLong { .. } => {
                AppError::invalid_field("title", message)
            }
            JobError::NoClient => AppError::invalid_field("clientId", message),
            JobError::InvalidSkills { .. } => AppError::invalid_field("requiredSkills", message),
            JobError::InvalidSalary { .. } | JobError::InvertedSalaryBand => {
                AppError::invalid_field("salaryMin", message)
            }
            JobError::FieldTooLong { field, .. } => AppError::invalid_field(field, message),
        }
    }
}

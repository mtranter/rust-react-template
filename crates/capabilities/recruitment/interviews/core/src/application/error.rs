use crate::domain::InterviewError;
use app_error::AppError;

impl From<InterviewError> for AppError {
    fn from(err: InterviewError) -> Self {
        let message = err.to_string();
        // Exhaustive on purpose: a new domain error must choose its mapping.
        match err {
            InterviewError::NoApplication => AppError::invalid_field("applicationId", message),
            InterviewError::InvalidDuration { .. } => {
                AppError::invalid_field("durationMinutes", message)
            }
            InterviewError::InvalidInterviewers { .. } => {
                AppError::invalid_field("interviewers", message)
            }
            InterviewError::FieldTooLong { field, .. } => AppError::invalid_field(field, message),
            InterviewError::NotScheduled(_) | InterviewError::Cancelled => {
                AppError::conflict(message)
            }
        }
    }
}

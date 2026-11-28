use crate::domain::ApplicationError;
use app_error::AppError;

impl From<ApplicationError> for AppError {
    fn from(err: ApplicationError) -> Self {
        // Exhaustive on purpose: a new domain error must choose its mapping.
        match err {
            ApplicationError::EmptyName | ApplicationError::NameTooLong { .. } => {
                AppError::invalid_field("name", err.to_string())
            }
        }
    }
}

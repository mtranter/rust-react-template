use crate::domain::CrmError;
use app_error::AppError;

impl From<CrmError> for AppError {
    fn from(err: CrmError) -> Self {
        let message = err.to_string();
        // Exhaustive on purpose: a new domain error must choose its mapping.
        match err {
            CrmError::Empty { field } | CrmError::TooLong { field, .. } => {
                AppError::invalid_field(field, message)
            }
            CrmError::ContactWithoutClient | CrmError::ClientOnContactOnly => {
                AppError::invalid_field("subject.clientId", message)
            }
            CrmError::NegativeValue => AppError::invalid_field("estimatedValue", message),
            CrmError::SameStage | CrmError::LeadClosed => AppError::invalid_field("stage", message),
            CrmError::NotWon | CrmError::AlreadyConverted => AppError::conflict(message),
        }
    }
}

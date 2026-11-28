use crate::domain::ClientError;
use app_error::AppError;

impl From<ClientError> for AppError {
    fn from(err: ClientError) -> Self {
        let message = err.to_string();
        // Exhaustive on purpose: a new domain error must choose its mapping.
        match err {
            ClientError::EmptyName | ClientError::NameTooLong { .. } => {
                AppError::invalid_field("name", message)
            }
            ClientError::FeeOutOfRange { .. } => AppError::invalid_field("feeBasisPoints", message),
            ClientError::TooManyContacts { .. } => AppError::invalid_field("contacts", message),
            ClientError::ContactWithoutName { index } => {
                AppError::invalid_field(format!("contacts[{index}].name"), message)
            }
            ClientError::InvalidContactEmail { index } => {
                AppError::invalid_field(format!("contacts[{index}].email"), message)
            }
            ClientError::DuplicateContact { index } => {
                AppError::invalid_field(format!("contacts[{index}].id"), message)
            }
            ClientError::FieldTooLong { field, .. } => AppError::invalid_field(field, message),
        }
    }
}

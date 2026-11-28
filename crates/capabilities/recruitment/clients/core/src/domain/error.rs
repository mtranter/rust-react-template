#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum ClientError {
    #[error("name must not be empty")]
    EmptyName,
    #[error("name must be at most {max} characters")]
    NameTooLong { max: usize },
    #[error("fee must be between 0 and {max} basis points")]
    FeeOutOfRange { max: u32 },
    #[error("at most {max} contacts")]
    TooManyContacts { max: usize },
    #[error("a contact needs a name")]
    ContactWithoutName { index: usize },
    #[error("not an email address")]
    InvalidContactEmail { index: usize },
    #[error("the same contact is listed twice")]
    DuplicateContact { index: usize },
    #[error("must be at most {max} characters")]
    FieldTooLong { field: &'static str, max: usize },
}

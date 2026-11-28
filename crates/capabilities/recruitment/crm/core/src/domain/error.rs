#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CrmError {
    #[error("{field} must not be empty")]
    Empty { field: &'static str },
    #[error("{field} must be at most {max} characters")]
    TooLong { field: &'static str, max: usize },
    #[error("a contact needs the client it belongs to")]
    ContactWithoutClient,
    #[error("only a contact names a client")]
    ClientOnContactOnly,
    #[error("estimated value must not be negative")]
    NegativeValue,
    #[error("the lead is already at that stage")]
    SameStage,
    #[error("a closed lead can't be edited or moved; reopen it by moving it to an open stage")]
    LeadClosed,
    #[error("only a won lead can be converted to a client")]
    NotWon,
    #[error("the lead has already been converted")]
    AlreadyConverted,
}

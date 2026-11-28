use super::{Listed, PageRequest};
use crate::domain::SubjectKind;
use app_error::AppResult;
use uuid::Uuid;

/// Someone or something a record can be about, from crm's copy of candidates
/// and clients.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct SubjectMatch {
    pub kind: SubjectKind,
    pub id: Uuid,
    pub name: String,
    /// A contact's client.
    pub client_id: Option<Uuid>,
    pub client_name: Option<String>,
}

#[async_trait::async_trait]
pub trait Subjects: Send + Sync {
    /// By name, case-insensitively by its start, of `kind` or of every kind;
    /// `unavailable` until the copy has caught up.
    async fn search(
        &self,
        name: &str,
        kind: Option<SubjectKind>,
        page: PageRequest,
    ) -> AppResult<Listed<SubjectMatch>>;
}

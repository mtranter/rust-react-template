//! Ids, timestamps, and the version are plain strings so the generated TS client
//! stays dependency-free.

use crate::application::{ApplicationSortKey, Versioned};
use crate::domain::Application;
use app_persistence::{Direction, Sort};
use app_web::SortParam;
use poem_openapi::{Enum, Object};

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CreateApplicationRequest {
    pub name: String,
}

/// Carries no version: it travels only in the `If-Match` header.
#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct RenameApplicationRequest {
    pub name: String,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct ApplicationResponse {
    pub id: String,
    pub name: String,
    pub created_at: String,
    /// Optimistic-concurrency version. Echo it back in `If-Match` to rename this
    /// application; a stale value is refused with `412 Precondition Failed`. Also
    /// mirrored in the `ETag` response header for single-item reads.
    pub version: String,
}

impl From<Versioned<Application>> for ApplicationResponse {
    fn from(versioned: Versioned<Application>) -> Self {
        let Versioned { entity: w, version } = versioned;
        Self {
            id: w.id().to_string(),
            name: w.name().to_string(),
            created_at: w.created_at().to_rfc3339(),
            version: version.as_i64().to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, Enum)]
pub enum ApplicationSort {
    #[oai(rename = "name")]
    NameAsc,
    #[oai(rename = "-name")]
    NameDesc,
    #[oai(rename = "createdAt")]
    CreatedAtAsc,
    #[oai(rename = "-createdAt")]
    CreatedAtDesc,
}

impl SortParam for ApplicationSort {
    type Key = ApplicationSortKey;

    fn sort(self) -> Sort<ApplicationSortKey> {
        let (key, direction) = match self {
            Self::NameAsc => (ApplicationSortKey::Name, Direction::Asc),
            Self::NameDesc => (ApplicationSortKey::Name, Direction::Desc),
            Self::CreatedAtAsc => (ApplicationSortKey::CreatedAt, Direction::Asc),
            Self::CreatedAtDesc => (ApplicationSortKey::CreatedAt, Direction::Desc),
        };
        Sort { key, direction }
    }
}

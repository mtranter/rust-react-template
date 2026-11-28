//! Ids, timestamps, and the version are plain strings so the generated TS client
//! stays dependency-free.

use crate::application::{CandidateSortKey, Versioned};
use crate::domain::{self, Candidate, CandidateProfile};
use app_persistence::{Direction, Sort};
use app_web::SortParam;
use poem_openapi::{Enum, Object};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
#[oai(rename_all = "camelCase")]
pub enum Seniority {
    Junior,
    Mid,
    Senior,
    Lead,
    Principal,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
#[oai(rename_all = "camelCase")]
pub enum RemotePreference {
    Onsite,
    Hybrid,
    Remote,
}

/// `active`: looking now; `passive`: open to the right role; `placed`; `archived`.
#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
#[oai(rename_all = "camelCase")]
pub enum CandidateStatus {
    Active,
    Passive,
    Placed,
    Archived,
}

macro_rules! mirror {
    ($web:ident, $domain:path, [$($v:ident),*]) => {
        impl From<$web> for $domain {
            fn from(v: $web) -> Self {
                use $domain as D;
                match v { $($web::$v => D::$v),* }
            }
        }
        impl From<$domain> for $web {
            fn from(v: $domain) -> Self {
                use $domain as D;
                match v { $(D::$v => $web::$v),* }
            }
        }
    };
}

mirror!(
    Seniority,
    domain::Seniority,
    [Junior, Mid, Senior, Lead, Principal]
);
mirror!(
    RemotePreference,
    domain::RemotePreference,
    [Onsite, Hybrid, Remote]
);
mirror!(
    CandidateStatus,
    domain::CandidateStatus,
    [Active, Passive, Placed, Archived]
);

/// A candidate's whole profile: registering sends it, and so does every edit,
/// replacing what was stored. It carries no version: that travels only in `If-Match`.
#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CandidateProfileRequest {
    pub name: String,
    pub email: Option<String>,
    /// Technologies and skills, e.g. `Rust`, `React`; duplicates ignoring case are dropped.
    #[oai(default)]
    pub skills: Vec<String>,
    pub seniority: Seniority,
    /// Where they live or want to work, free text (`Berlin`, `London, UK`).
    #[oai(default)]
    pub location: String,
    pub remote_preference: RemotePreference,
    /// Yearly, in whole currency units.
    pub salary_expectation: Option<i64>,
    pub status: CandidateStatus,
    /// The recruiter's private notes; never published to other modules.
    #[oai(default)]
    pub notes: String,
}

impl From<CandidateProfileRequest> for CandidateProfile {
    fn from(r: CandidateProfileRequest) -> Self {
        Self {
            name: r.name,
            email: r.email,
            skills: r.skills,
            seniority: r.seniority.into(),
            location: r.location,
            remote_preference: r.remote_preference.into(),
            salary_expectation: r.salary_expectation,
            status: r.status.into(),
            notes: r.notes,
        }
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CandidateResponse {
    pub id: String,
    pub name: String,
    pub email: Option<String>,
    pub skills: Vec<String>,
    pub seniority: Seniority,
    pub location: String,
    pub remote_preference: RemotePreference,
    pub salary_expectation: Option<i64>,
    pub status: CandidateStatus,
    pub notes: String,
    pub created_at: String,
    /// Optimistic-concurrency version. Echo it back in `If-Match` to edit this
    /// candidate; a stale value is refused with `412 Precondition Failed`. Also
    /// mirrored in the `ETag` response header for single-item reads.
    pub version: String,
}

impl From<Versioned<Candidate>> for CandidateResponse {
    fn from(versioned: Versioned<Candidate>) -> Self {
        let Versioned { entity: c, version } = versioned;
        Self {
            id: c.id().to_string(),
            name: c.name().to_string(),
            email: c.email().map(str::to_string),
            skills: c.skills().to_vec(),
            seniority: c.seniority().into(),
            location: c.location().to_string(),
            remote_preference: c.remote_preference().into(),
            salary_expectation: c.salary_expectation(),
            status: c.status().into(),
            notes: c.notes().to_string(),
            created_at: c.created_at().to_rfc3339(),
            version: version.as_i64().to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, Enum)]
pub enum CandidateSort {
    #[oai(rename = "name")]
    NameAsc,
    #[oai(rename = "-name")]
    NameDesc,
    #[oai(rename = "createdAt")]
    CreatedAtAsc,
    #[oai(rename = "-createdAt")]
    CreatedAtDesc,
    #[oai(rename = "salaryExpectation")]
    SalaryAsc,
    #[oai(rename = "-salaryExpectation")]
    SalaryDesc,
}

impl SortParam for CandidateSort {
    type Key = CandidateSortKey;

    fn sort(self) -> Sort<CandidateSortKey> {
        let (key, direction) = match self {
            Self::NameAsc => (CandidateSortKey::Name, Direction::Asc),
            Self::NameDesc => (CandidateSortKey::Name, Direction::Desc),
            Self::CreatedAtAsc => (CandidateSortKey::CreatedAt, Direction::Asc),
            Self::CreatedAtDesc => (CandidateSortKey::CreatedAt, Direction::Desc),
            Self::SalaryAsc => (CandidateSortKey::SalaryExpectation, Direction::Asc),
            Self::SalaryDesc => (CandidateSortKey::SalaryExpectation, Direction::Desc),
        };
        Sort { key, direction }
    }
}

//! Ids, timestamps, and the version are plain strings so the generated TS client
//! stays dependency-free.

use crate::application::{InterviewListing, InterviewSortKey};
use crate::domain::{InterviewKind, InterviewOutcome, InterviewStatus, Slot};
use app_error::AppError;
use app_persistence::{Direction, Sort};
use app_web::{ApiResult, SortParam};
use chrono::{DateTime, Utc};
use poem_openapi::{Enum, Object};

macro_rules! dto {
    ($dto:ident <-> $domain:ident { $($variant:ident),+ $(,)? }) => {
        #[derive(Debug, Clone, Copy, Enum)]
        #[oai(rename_all = "snake_case")]
        pub enum $dto {
            $($variant),+
        }

        impl From<$dto> for $domain {
            fn from(v: $dto) -> Self {
                match v {
                    $($dto::$variant => Self::$variant),+
                }
            }
        }

        impl From<$domain> for $dto {
            fn from(v: $domain) -> Self {
                match v {
                    $($domain::$variant => Self::$variant),+
                }
            }
        }
    };
}

dto!(InterviewKindDto <-> InterviewKind { Phone, Video, Onsite, Technical, Final });
dto!(InterviewStatusDto <-> InterviewStatus { Scheduled, Completed, Cancelled });
dto!(InterviewOutcomeDto <-> InterviewOutcome { Passed, Rejected, OnHold });

pub(super) fn parse_time(field: &str, raw: &str) -> ApiResult<DateTime<Utc>> {
    DateTime::parse_from_rfc3339(raw)
        .map(|t| t.with_timezone(&Utc))
        .map_err(|_| AppError::invalid_field(field, "expected an RFC 3339 timestamp").into())
}

pub(super) fn parse_uuid(field: &str, raw: &str) -> ApiResult<uuid::Uuid> {
    raw.parse()
        .map_err(|_| AppError::invalid_field(field, format!("invalid {field}")).into())
}

/// When, how and with whom, whole: a reschedule replaces every field.
#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct SlotRequest {
    pub kind: InterviewKindDto,
    /// RFC 3339, e.g. `2026-12-01T14:00:00Z`.
    pub scheduled_at: String,
    /// 5 to 480 minutes.
    pub duration_minutes: i32,
    /// Who interviews: names or emails, up to 20.
    #[oai(default)]
    pub interviewers: Vec<String>,
    /// A room, an address or a call link.
    #[oai(default)]
    pub location: String,
}

impl SlotRequest {
    pub fn into_slot(self) -> ApiResult<Slot> {
        Ok(Slot {
            kind: self.kind.into(),
            scheduled_at: parse_time("scheduledAt", &self.scheduled_at)?,
            duration_minutes: self.duration_minutes,
            interviewers: self.interviewers,
            location: self.location,
        })
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct ScheduleInterviewRequest {
    /// The pipeline application being interviewed for (from `list_applications`).
    pub application_id: String,
    #[oai(flatten)]
    pub slot: SlotRequest,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct RecordOutcomeRequest {
    pub outcome: InterviewOutcomeDto,
    /// The interviewers' notes; private to interviews, never published.
    #[oai(default)]
    pub feedback: String,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct InterviewResponse {
    pub id: String,
    pub application_id: String,
    /// The application's candidate and job, absent while pipeline's copy lacks it.
    pub candidate_id: Option<String>,
    pub job_id: Option<String>,
    pub candidate_name: Option<String>,
    pub job_title: Option<String>,
    pub kind: InterviewKindDto,
    pub scheduled_at: String,
    pub duration_minutes: i32,
    pub interviewers: Vec<String>,
    pub location: String,
    pub status: InterviewStatusDto,
    pub outcome: Option<InterviewOutcomeDto>,
    pub feedback: String,
    pub created_at: String,
    /// Optimistic-concurrency version. Echo it back in `If-Match` to change this
    /// interview; a stale value is refused with `412 Precondition Failed`. Also
    /// mirrored in the `ETag` response header for single-item reads.
    pub version: String,
}

impl From<InterviewListing> for InterviewResponse {
    fn from(l: InterviewListing) -> Self {
        let i = l.interview.entity;
        let slot = i.slot();
        Self {
            id: i.id().to_string(),
            application_id: i.application_id().to_string(),
            candidate_id: l.candidate_id.map(|id| id.to_string()),
            job_id: l.job_id.map(|id| id.to_string()),
            candidate_name: l.candidate_name,
            job_title: l.job_title,
            kind: slot.kind.into(),
            scheduled_at: slot.scheduled_at.to_rfc3339(),
            duration_minutes: slot.duration_minutes,
            interviewers: slot.interviewers.clone(),
            location: slot.location.clone(),
            status: i.status().into(),
            outcome: i.outcome().map(Into::into),
            feedback: i.feedback().to_string(),
            created_at: i.created_at().to_rfc3339(),
            version: l.interview.version.as_i64().to_string(),
        }
    }
}

#[derive(Debug, Clone, Copy, Enum)]
pub enum InterviewSort {
    #[oai(rename = "scheduledAt")]
    ScheduledAtAsc,
    #[oai(rename = "-scheduledAt")]
    ScheduledAtDesc,
    #[oai(rename = "candidateName")]
    CandidateNameAsc,
    #[oai(rename = "-candidateName")]
    CandidateNameDesc,
    #[oai(rename = "jobTitle")]
    JobTitleAsc,
    #[oai(rename = "-jobTitle")]
    JobTitleDesc,
    #[oai(rename = "status")]
    StatusAsc,
    #[oai(rename = "-status")]
    StatusDesc,
    #[oai(rename = "createdAt")]
    CreatedAtAsc,
    #[oai(rename = "-createdAt")]
    CreatedAtDesc,
}

impl SortParam for InterviewSort {
    type Key = InterviewSortKey;

    fn sort(self) -> Sort<InterviewSortKey> {
        use InterviewSortKey as K;
        let (key, direction) = match self {
            Self::ScheduledAtAsc => (K::ScheduledAt, Direction::Asc),
            Self::ScheduledAtDesc => (K::ScheduledAt, Direction::Desc),
            Self::CandidateNameAsc => (K::CandidateName, Direction::Asc),
            Self::CandidateNameDesc => (K::CandidateName, Direction::Desc),
            Self::JobTitleAsc => (K::JobTitle, Direction::Asc),
            Self::JobTitleDesc => (K::JobTitle, Direction::Desc),
            Self::StatusAsc => (K::Status, Direction::Asc),
            Self::StatusDesc => (K::Status, Direction::Desc),
            Self::CreatedAtAsc => (K::CreatedAt, Direction::Asc),
            Self::CreatedAtDesc => (K::CreatedAt, Direction::Desc),
        };
        Sort { key, direction }
    }
}

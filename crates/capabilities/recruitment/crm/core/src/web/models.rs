//! Ids, timestamps, dates and the version are plain strings so the generated
//! TS client stays dependency-free. Dates are `YYYY-MM-DD`, timestamps RFC 3339.

use crate::application::{
    ActivitySortKey, ActivityView, LeadSortKey, SubjectMatch, TaskSortKey, TaskView, Versioned,
};
use crate::domain::{Lead, Subject};
use app_persistence::{Direction, Sort};
use app_web::SortParam;
use poem_openapi::{Enum, Object};

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
#[oai(rename_all = "lowercase")]
pub enum CrmSubjectKindDto {
    Candidate,
    Client,
    Contact,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
#[oai(rename_all = "lowercase")]
pub enum CrmActivityKindDto {
    Call,
    Email,
    Meeting,
    Note,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
#[oai(rename_all = "lowercase")]
pub enum CrmLeadStageDto {
    Prospect,
    Contacted,
    Meeting,
    Proposal,
    Won,
    Lost,
}

#[derive(Debug, Clone, Copy, PartialEq, Eq, Enum)]
#[oai(rename_all = "camelCase")]
pub enum CrmDueDto {
    Today,
    Overdue,
    TodayOrOverdue,
    Upcoming,
}

/// Who or what a record is about. A contact also names its client.
#[derive(Debug, Clone, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmSubjectDto {
    pub kind: CrmSubjectKindDto,
    pub id: String,
    pub client_id: Option<String>,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmSubjectResponse {
    pub kind: CrmSubjectKindDto,
    pub id: String,
    pub client_id: Option<String>,
    /// From crm's copy of candidates and clients; absent until it has them.
    pub name: Option<String>,
    pub client_name: Option<String>,
}

pub(super) fn subject_response(
    subject: Subject,
    name: Option<String>,
    client_name: Option<String>,
) -> CrmSubjectResponse {
    CrmSubjectResponse {
        kind: subject.kind().into(),
        id: subject.id().to_string(),
        client_id: subject.client_id().map(|c| c.to_string()),
        name,
        client_name,
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmActivityRequest {
    pub kind: CrmActivityKindDto,
    /// One line: what happened.
    pub summary: String,
    #[oai(default)]
    pub body: String,
    /// When it happened; now if absent.
    pub occurred_at: Option<String>,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmLogActivityRequest {
    pub subject: CrmSubjectDto,
    #[oai(flatten)]
    pub activity: CrmActivityRequest,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmActivityResponse {
    pub id: String,
    pub subject: CrmSubjectResponse,
    pub kind: CrmActivityKindDto,
    pub summary: String,
    pub body: String,
    pub occurred_at: String,
    /// The recruiter's subject who logged it.
    pub logged_by: String,
    pub created_at: String,
    pub version: String,
}

impl From<ActivityView> for CrmActivityResponse {
    fn from(view: ActivityView) -> Self {
        let Versioned { entity: a, version } = view.activity;
        Self {
            id: a.id().to_string(),
            subject: subject_response(a.subject(), view.subject_name, view.client_name),
            kind: a.kind().into(),
            summary: a.summary().into(),
            body: a.body().into(),
            occurred_at: a.occurred_at().to_rfc3339(),
            logged_by: a.logged_by().into(),
            created_at: a.created_at().to_rfc3339(),
            version: version.as_i64().to_string(),
        }
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmTaskRequest {
    pub title: String,
    #[oai(default)]
    pub notes: String,
    /// `YYYY-MM-DD`.
    pub due_on: String,
    /// The owning recruiter's subject; the caller if absent.
    pub owner: Option<String>,
    pub subject: Option<CrmSubjectDto>,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmSetTaskDoneRequest {
    pub done: bool,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmTaskResponse {
    pub id: String,
    pub title: String,
    pub notes: String,
    pub due_on: String,
    pub owner: String,
    pub subject: Option<CrmSubjectResponse>,
    pub done: bool,
    pub completed_at: Option<String>,
    pub created_at: String,
    pub version: String,
}

impl From<TaskView> for CrmTaskResponse {
    fn from(view: TaskView) -> Self {
        let Versioned { entity: t, version } = view.task;
        Self {
            id: t.id().to_string(),
            title: t.title().into(),
            notes: t.notes().into(),
            due_on: t.due_on().to_string(),
            owner: t.owner().into(),
            subject: t
                .subject()
                .map(|s| subject_response(s, view.subject_name, None)),
            done: t.is_done(),
            completed_at: t.completed_at().map(|c| c.to_rfc3339()),
            created_at: t.created_at().to_rfc3339(),
            version: version.as_i64().to_string(),
        }
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmLeadRequest {
    pub company: String,
    pub contact_name: Option<String>,
    pub contact_email: Option<String>,
    /// Estimated fee, whole currency units.
    pub estimated_value: Option<i64>,
    /// The owning recruiter's subject; the caller if absent.
    pub owner: Option<String>,
    #[oai(default)]
    pub notes: String,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmMoveLeadRequest {
    pub stage: CrmLeadStageDto,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmConvertLeadRequest {
    /// The client made for it in `clients` (create_client).
    pub client_id: String,
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmLeadResponse {
    pub id: String,
    pub company: String,
    pub contact_name: Option<String>,
    pub contact_email: Option<String>,
    pub estimated_value: Option<i64>,
    pub owner: String,
    pub notes: String,
    pub stage: CrmLeadStageDto,
    pub client_id: Option<String>,
    pub created_at: String,
    pub version: String,
}

impl From<Versioned<Lead>> for CrmLeadResponse {
    fn from(v: Versioned<Lead>) -> Self {
        let Versioned { entity: l, version } = v;
        Self {
            id: l.id().to_string(),
            company: l.company().into(),
            contact_name: l.contact_name().map(Into::into),
            contact_email: l.contact_email().map(Into::into),
            estimated_value: l.estimated_value(),
            owner: l.owner().into(),
            notes: l.notes().into(),
            stage: l.stage().into(),
            client_id: l.client_id().map(|c| c.to_string()),
            created_at: l.created_at().to_rfc3339(),
            version: version.as_i64().to_string(),
        }
    }
}

#[derive(Debug, Object)]
#[oai(rename_all = "camelCase")]
pub struct CrmSubjectMatchResponse {
    pub kind: CrmSubjectKindDto,
    pub id: String,
    pub name: String,
    pub client_id: Option<String>,
    pub client_name: Option<String>,
}

impl From<SubjectMatch> for CrmSubjectMatchResponse {
    fn from(m: SubjectMatch) -> Self {
        Self {
            kind: m.kind.into(),
            id: m.id.to_string(),
            name: m.name,
            client_id: m.client_id.map(|c| c.to_string()),
            client_name: m.client_name,
        }
    }
}

macro_rules! sort_param {
    ($name:ident, $key:ty, { $($variant:ident = $raw:literal => $k:ident $dir:ident),* $(,)? }) => {
        #[derive(Debug, Clone, Copy, Enum)]
        pub enum $name {
            $(#[oai(rename = $raw)] $variant,)*
        }

        impl SortParam for $name {
            type Key = $key;

            fn sort(self) -> Sort<$key> {
                let (key, direction) = match self {
                    $(Self::$variant => (<$key>::$k, Direction::$dir),)*
                };
                Sort { key, direction }
            }
        }
    };
}

sort_param!(CrmActivitySort, ActivitySortKey, {
    OccurredAtAsc = "occurredAt" => OccurredAt Asc,
    OccurredAtDesc = "-occurredAt" => OccurredAt Desc,
    CreatedAtAsc = "createdAt" => CreatedAt Asc,
    CreatedAtDesc = "-createdAt" => CreatedAt Desc,
});

sort_param!(CrmTaskSort, TaskSortKey, {
    DueOnAsc = "dueOn" => DueOn Asc,
    DueOnDesc = "-dueOn" => DueOn Desc,
    CreatedAtAsc = "createdAt" => CreatedAt Asc,
    CreatedAtDesc = "-createdAt" => CreatedAt Desc,
});

sort_param!(CrmLeadSort, LeadSortKey, {
    CreatedAtAsc = "createdAt" => CreatedAt Asc,
    CreatedAtDesc = "-createdAt" => CreatedAt Desc,
    CompanyAsc = "company" => Company Asc,
    CompanyDesc = "-company" => Company Desc,
    ValueAsc = "estimatedValue" => EstimatedValue Asc,
    ValueDesc = "-estimatedValue" => EstimatedValue Desc,
});

mod conversions {
    use super::*;
    use crate::domain::{ActivityKind, LeadStage, SubjectKind};

    macro_rules! both_ways {
        ($dto:ident, $domain:ident, [$($v:ident),*]) => {
            impl From<$domain> for $dto {
                fn from(v: $domain) -> Self {
                    match v { $($domain::$v => Self::$v,)* }
                }
            }
            impl From<$dto> for $domain {
                fn from(v: $dto) -> Self {
                    match v { $($dto::$v => Self::$v,)* }
                }
            }
        };
    }

    both_ways!(CrmSubjectKindDto, SubjectKind, [Candidate, Client, Contact]);
    both_ways!(
        CrmActivityKindDto,
        ActivityKind,
        [Call, Email, Meeting, Note]
    );
    both_ways!(
        CrmLeadStageDto,
        LeadStage,
        [Prospect, Contacted, Meeting, Proposal, Won, Lost]
    );
}

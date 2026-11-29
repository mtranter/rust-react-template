use super::models::{
    CrmActivityRequest, CrmDueDto, CrmLeadRequest, CrmSubjectDto, CrmSubjectKindDto, CrmTaskRequest,
};
use crate::application::{DueWindow, LeadInput, TaskInput};
use crate::domain::{ActivityDetails, Subject, SubjectKind};
use app_error::AppError;
use app_web::ApiResult;
use chrono::{DateTime, NaiveDate, Utc};
use uuid::Uuid;

pub(super) fn uuid(raw: &str, path: &str) -> ApiResult<Uuid> {
    raw.parse()
        .map_err(|_| AppError::invalid_field(path, "not a valid id").into())
}

pub(super) fn not_found(raw: &str, what: &str) -> ApiResult<Uuid> {
    raw.parse().map_err(|_| AppError::not_found(what).into())
}

pub(super) fn subject(dto: CrmSubjectDto, path: &str) -> ApiResult<Subject> {
    let client_id = dto
        .client_id
        .map(|c| uuid(&c, &format!("{path}.clientId")))
        .transpose()?;
    Subject::new(
        dto.kind.into(),
        uuid(&dto.id, &format!("{path}.id"))?,
        client_id,
    )
    .map_err(|e| AppError::from(e).into())
}

fn date(raw: &str, path: &str) -> ApiResult<NaiveDate> {
    raw.parse()
        .map_err(|_| AppError::invalid_field(path, "not a YYYY-MM-DD date").into())
}

pub(super) fn activity_details(
    req: CrmActivityRequest,
    now: DateTime<Utc>,
) -> ApiResult<ActivityDetails> {
    let occurred_at = match req.occurred_at {
        Some(raw) => DateTime::parse_from_rfc3339(&raw)
            .map(|at| at.to_utc())
            .map_err(|_| AppError::invalid_field("occurredAt", "not an RFC 3339 time"))?,
        None => now,
    };
    Ok(ActivityDetails {
        kind: req.kind.into(),
        summary: req.summary,
        body: req.body,
        occurred_at,
    })
}

pub(super) fn task_input(req: CrmTaskRequest) -> ApiResult<TaskInput> {
    Ok(TaskInput {
        title: req.title,
        notes: req.notes,
        due_on: date(&req.due_on, "dueOn")?,
        owner: req.owner,
        subject: req.subject.map(|s| subject(s, "subject")).transpose()?,
    })
}

impl From<CrmLeadRequest> for LeadInput {
    fn from(req: CrmLeadRequest) -> Self {
        LeadInput {
            company: req.company,
            contact_name: req.contact_name,
            contact_email: req.contact_email,
            estimated_value: req.estimated_value,
            owner: req.owner,
            notes: req.notes,
        }
    }
}

pub(super) fn subject_filter(
    kind: Option<CrmSubjectKindDto>,
    id: Option<String>,
) -> ApiResult<Option<(SubjectKind, Uuid)>> {
    match (kind, id) {
        (Some(kind), Some(id)) => Ok(Some((kind.into(), uuid(&id, "subjectId")?))),
        (None, None) => Ok(None),
        _ => Err(AppError::validation("subjectKind and subjectId go together").into()),
    }
}

impl From<CrmDueDto> for DueWindow {
    fn from(due: CrmDueDto) -> Self {
        match due {
            CrmDueDto::Today => DueWindow::Today,
            CrmDueDto::Overdue => DueWindow::Overdue,
            CrmDueDto::TodayOrOverdue => DueWindow::TodayOrOverdue,
            CrmDueDto::Upcoming => DueWindow::Upcoming,
        }
    }
}

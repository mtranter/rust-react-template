use super::models::{
    CrmActivityRequest, CrmActivityResponse, CrmActivitySort, CrmConvertLeadRequest, CrmDueDto,
    CrmLeadRequest, CrmLeadResponse, CrmLeadSort, CrmLeadStageDto, CrmLogActivityRequest,
    CrmMoveLeadRequest, CrmSetTaskDoneRequest, CrmSubjectDto, CrmSubjectKindDto,
    CrmSubjectMatchResponse, CrmTaskRequest, CrmTaskResponse, CrmTaskSort,
};
use crate::application::{
    ActivityFilter, ActivityView, CrmService, DueWindow, LeadFilter, LeadInput, PageRequest,
    TaskFilter, TaskInput, TaskView, Versioned,
};
use crate::domain::{ActivityDetails, ActivityId, Lead, LeadId, Subject, SubjectKind, TaskId};
use app_error::AppError;
use app_web::{ApiResult, Caller, ListResult, WithETag, if_match_version, paged, sorts};
use chrono::{DateTime, NaiveDate, Utc};
use poem::web::Data;
use poem_openapi::{
    ApiResponse, OpenApi, Tags,
    param::{Header, Path, Query},
    payload::Json,
};
use uuid::Uuid;

#[derive(Tags)]
enum ApiTag {
    Crm,
}

#[derive(ApiResponse)]
enum Deleted {
    #[oai(status = 204)]
    Deleted,
}

fn uuid(raw: &str, path: &str) -> ApiResult<Uuid> {
    raw.parse()
        .map_err(|_| AppError::invalid_field(path, "not a valid id").into())
}

fn not_found(raw: &str, what: &str) -> ApiResult<Uuid> {
    raw.parse().map_err(|_| AppError::not_found(what).into())
}

fn subject(dto: CrmSubjectDto, path: &str) -> ApiResult<Subject> {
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

fn activity_details(req: CrmActivityRequest, now: DateTime<Utc>) -> ApiResult<ActivityDetails> {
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

fn task_input(req: CrmTaskRequest) -> ApiResult<TaskInput> {
    Ok(TaskInput {
        title: req.title,
        notes: req.notes,
        due_on: date(&req.due_on, "dueOn")?,
        owner: req.owner,
        subject: req.subject.map(|s| subject(s, "subject")).transpose()?,
    })
}

fn lead_input(req: CrmLeadRequest) -> LeadInput {
    LeadInput {
        company: req.company,
        contact_name: req.contact_name,
        contact_email: req.contact_email,
        estimated_value: req.estimated_value,
        owner: req.owner,
        notes: req.notes,
    }
}

fn activity_tagged(v: ActivityView) -> WithETag<CrmActivityResponse> {
    let version = v.activity.version;
    WithETag::new(v.into(), version)
}

fn task_tagged(v: TaskView) -> WithETag<CrmTaskResponse> {
    let version = v.task.version;
    WithETag::new(v.into(), version)
}

fn lead_tagged(v: Versioned<Lead>) -> WithETag<CrmLeadResponse> {
    let version = v.version;
    WithETag::new(v.into(), version)
}

fn subject_filter(
    kind: Option<CrmSubjectKindDto>,
    id: Option<String>,
) -> ApiResult<Option<(SubjectKind, Uuid)>> {
    match (kind, id) {
        (Some(kind), Some(id)) => Ok(Some((kind.into(), uuid(&id, "subjectId")?))),
        (None, None) => Ok(None),
        _ => Err(AppError::validation("subjectKind and subjectId go together").into()),
    }
}

/// Unit struct so `dump-spec` can build the spec without a database.
#[derive(Default)]
pub struct CrmEndpoints;

#[OpenApi(prefix_path = "/crm", tag = "ApiTag::Crm")]
impl CrmEndpoints {
    /// Log a call, email, meeting or note against a candidate, a client, or one
    /// of a client's contacts (a contact also names its client). Logged by the
    /// caller; `occurredAt` defaults to now.
    #[oai(path = "/activities", method = "post", operation_id = "log_activity")]
    async fn log_activity(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        body: Json<CrmLogActivityRequest>,
    ) -> ApiResult<WithETag<CrmActivityResponse>> {
        let subject = subject(body.0.subject, "subject")?;
        let details = activity_details(body.0.activity, crm.0.now())?;
        Ok(activity_tagged(
            crm.0.log_activity(&caller, subject, details).await?,
        ))
    }

    /// Fetch one logged activity, with its subject's name. Its version is in the `ETag`.
    #[oai(
        path = "/activities/:id",
        method = "get",
        operation_id = "get_activity"
    )]
    async fn get_activity(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        id: Path<String>,
    ) -> ApiResult<WithETag<CrmActivityResponse>> {
        let id = ActivityId::from_uuid(not_found(&id.0, "activity")?);
        Ok(activity_tagged(crm.0.get_activity(&caller, id).await?))
    }

    /// Correct a logged activity's kind, summary, body or time (not its
    /// subject). Requires `If-Match` with its version.
    #[oai(
        path = "/activities/:id",
        method = "put",
        operation_id = "edit_activity"
    )]
    async fn edit_activity(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<CrmActivityRequest>,
    ) -> ApiResult<WithETag<CrmActivityResponse>> {
        let expected = if_match_version(if_match.0)?;
        let id = ActivityId::from_uuid(not_found(&id.0, "activity")?);
        let details = activity_details(body.0, crm.0.now())?;
        Ok(activity_tagged(
            crm.0.edit_activity(&caller, id, details, expected).await?,
        ))
    }

    /// Delete a logged activity. Requires `If-Match` with its version.
    #[oai(
        path = "/activities/:id",
        method = "delete",
        operation_id = "delete_activity"
    )]
    async fn delete_activity(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
    ) -> ApiResult<Deleted> {
        let expected = if_match_version(if_match.0)?;
        let id = ActivityId::from_uuid(not_found(&id.0, "activity")?);
        crm.0.delete_activity(&caller, id, expected).await?;
        Ok(Deleted::Deleted)
    }

    /// The activity timeline, most recent first, paginated: everything, or one
    /// subject's (`subjectKind` with `subjectId`), or a client's own and its
    /// contacts' (`clientId`).
    #[oai(path = "/activities", method = "get", operation_id = "list_activities")]
    #[allow(clippy::too_many_arguments)]
    async fn list_activities(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        #[oai(name = "subjectKind")] subject_kind: Query<Option<CrmSubjectKindDto>>,
        #[oai(name = "subjectId")] subject_id: Query<Option<String>>,
        #[oai(name = "clientId")] client_id: Query<Option<String>>,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
        sort: Query<Option<Vec<CrmActivitySort>>>,
    ) -> ApiResult<Json<ListResult<CrmActivityResponse>>> {
        let filter = ActivityFilter {
            subject: subject_filter(subject_kind.0, subject_id.0)?,
            client: client_id.0.map(|c| uuid(&c, "clientId")).transpose()?,
        };
        let query = paged(limit.0, offset.0).sorted(sorts(sort.0));
        let page = query.page;
        let listed = crm.0.list_activities(&caller, filter, query).await?;
        Ok(Json(ListResult::new(listed, page)))
    }

    /// Find a candidate, client or contact to log against by the start of
    /// their name, ignoring case. Served from crm's copy of candidates and
    /// clients, so a new one shows once the worker has delivered it.
    #[oai(
        path = "/subjects",
        method = "get",
        operation_id = "search_crm_subjects"
    )]
    async fn search_subjects(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        name: Query<String>,
        kind: Query<Option<CrmSubjectKindDto>>,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
    ) -> ApiResult<Json<ListResult<CrmSubjectMatchResponse>>> {
        let page = PageRequest::new(limit.0, offset.0);
        let found = crm
            .0
            .search_subjects(&caller, &name.0, kind.0.map(Into::into), page)
            .await?;
        Ok(Json(ListResult::new(found, Some(page))))
    }

    /// Make a follow-up task due on a date, optionally about a candidate,
    /// client or contact. Owned by `owner`, else the caller. `TaskDue` is
    /// announced when its date starts if it is still open.
    #[oai(path = "/tasks", method = "post", operation_id = "create_task")]
    async fn create_task(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        body: Json<CrmTaskRequest>,
    ) -> ApiResult<WithETag<CrmTaskResponse>> {
        Ok(task_tagged(
            crm.0.create_task(&caller, task_input(body.0)?).await?,
        ))
    }

    /// Fetch one follow-up task. Its version is in the `ETag`.
    #[oai(path = "/tasks/:id", method = "get", operation_id = "get_task")]
    async fn get_task(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        id: Path<String>,
    ) -> ApiResult<WithETag<CrmTaskResponse>> {
        let id = TaskId::from_uuid(not_found(&id.0, "task")?);
        Ok(task_tagged(crm.0.get_task(&caller, id).await?))
    }

    /// Replace a task's title, notes, due date, owner and subject. Requires
    /// `If-Match` with its version.
    #[oai(path = "/tasks/:id", method = "put", operation_id = "edit_task")]
    async fn edit_task(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<CrmTaskRequest>,
    ) -> ApiResult<WithETag<CrmTaskResponse>> {
        let expected = if_match_version(if_match.0)?;
        let id = TaskId::from_uuid(not_found(&id.0, "task")?);
        Ok(task_tagged(
            crm.0
                .edit_task(&caller, id, task_input(body.0)?, expected)
                .await?,
        ))
    }

    /// Mark a task done, or open again. Requires `If-Match` with its version.
    #[oai(
        path = "/tasks/:id/done",
        method = "put",
        operation_id = "set_task_done"
    )]
    async fn set_task_done(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<CrmSetTaskDoneRequest>,
    ) -> ApiResult<WithETag<CrmTaskResponse>> {
        let expected = if_match_version(if_match.0)?;
        let id = TaskId::from_uuid(not_found(&id.0, "task")?);
        Ok(task_tagged(
            crm.0
                .set_task_done(&caller, id, body.0.done, expected)
                .await?,
        ))
    }

    /// Follow-up tasks, soonest due first, paginated, filtered by `owner`,
    /// `done`, `due` (`today`, `overdue`, `todayOrOverdue`, `upcoming`: open
    /// tasks only, by today's UTC date) and subject.
    #[oai(path = "/tasks", method = "get", operation_id = "list_tasks")]
    #[allow(clippy::too_many_arguments)]
    async fn list_tasks(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        owner: Query<Option<String>>,
        done: Query<Option<bool>>,
        due: Query<Option<CrmDueDto>>,
        #[oai(name = "subjectKind")] subject_kind: Query<Option<CrmSubjectKindDto>>,
        #[oai(name = "subjectId")] subject_id: Query<Option<String>>,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
        sort: Query<Option<Vec<CrmTaskSort>>>,
    ) -> ApiResult<Json<ListResult<CrmTaskResponse>>> {
        let filter = TaskFilter {
            owner: owner.0,
            done: done.0,
            due: due.0.map(|d| (window(d), crm.0.today())),
            subject: subject_filter(subject_kind.0, subject_id.0)?,
        };
        let query = paged(limit.0, offset.0).sorted(sorts(sort.0));
        let page = query.page;
        let listed = crm.0.list_tasks(&caller, filter, query).await?;
        Ok(Json(ListResult::new(listed, page)))
    }

    /// The caller's own open tasks due today or overdue (or as `due` says),
    /// soonest due first: "what do I need to do today".
    #[oai(path = "/tasks/mine", method = "get", operation_id = "list_my_tasks")]
    async fn list_my_tasks(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        due: Query<Option<CrmDueDto>>,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
    ) -> ApiResult<Json<ListResult<CrmTaskResponse>>> {
        let filter = TaskFilter {
            owner: Some(crm.0.me(&caller)?),
            done: Some(false),
            due: Some((
                window(due.0.unwrap_or(CrmDueDto::TodayOrOverdue)),
                crm.0.today(),
            )),
            subject: None,
        };
        let query = paged(limit.0, offset.0);
        let page = query.page;
        let listed = crm.0.list_tasks(&caller, filter, query).await?;
        Ok(Json(ListResult::new(listed, page)))
    }

    /// Open a business-development lead for a prospect company, at stage
    /// `prospect`, owned by `owner`, else the caller.
    #[oai(path = "/leads", method = "post", operation_id = "open_lead")]
    async fn open_lead(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        body: Json<CrmLeadRequest>,
    ) -> ApiResult<WithETag<CrmLeadResponse>> {
        Ok(lead_tagged(
            crm.0.open_lead(&caller, lead_input(body.0)).await?,
        ))
    }

    /// Fetch one lead. Its version is in the `ETag`.
    #[oai(path = "/leads/:id", method = "get", operation_id = "get_lead")]
    async fn get_lead(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        id: Path<String>,
    ) -> ApiResult<WithETag<CrmLeadResponse>> {
        let id = LeadId::from_uuid(not_found(&id.0, "lead")?);
        Ok(lead_tagged(crm.0.get_lead(&caller, id).await?))
    }

    /// Replace a lead's company, contact, value, owner and notes (not its
    /// stage: move_lead). Refused once converted. Requires `If-Match`.
    #[oai(path = "/leads/:id", method = "put", operation_id = "edit_lead")]
    async fn edit_lead(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<CrmLeadRequest>,
    ) -> ApiResult<WithETag<CrmLeadResponse>> {
        let expected = if_match_version(if_match.0)?;
        let id = LeadId::from_uuid(not_found(&id.0, "lead")?);
        Ok(lead_tagged(
            crm.0
                .edit_lead(&caller, id, lead_input(body.0), expected)
                .await?,
        ))
    }

    /// Move a lead to a stage: prospect, contacted, meeting, proposal, won or
    /// lost (any order, so a lost lead can be revived). Refused once converted.
    /// Requires `If-Match`.
    #[oai(path = "/leads/:id/stage", method = "put", operation_id = "move_lead")]
    async fn move_lead(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<CrmMoveLeadRequest>,
    ) -> ApiResult<WithETag<CrmLeadResponse>> {
        let expected = if_match_version(if_match.0)?;
        let id = LeadId::from_uuid(not_found(&id.0, "lead")?);
        Ok(lead_tagged(
            crm.0
                .move_lead(&caller, id, body.0.stage.into(), expected)
                .await?,
        ))
    }

    /// Link a won lead to the client made for it with create_client, once:
    /// `409` if it isn't won or is already converted. Requires `If-Match`.
    #[oai(
        path = "/leads/:id/conversion",
        method = "put",
        operation_id = "convert_lead"
    )]
    async fn convert_lead(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<CrmConvertLeadRequest>,
    ) -> ApiResult<WithETag<CrmLeadResponse>> {
        let expected = if_match_version(if_match.0)?;
        let id = LeadId::from_uuid(not_found(&id.0, "lead")?);
        let client = uuid(&body.0.client_id, "clientId")?;
        Ok(lead_tagged(
            crm.0.convert_lead(&caller, id, client, expected).await?,
        ))
    }

    /// The business-development pipeline, most recent first, paginated,
    /// filtered by `stage` and `owner`.
    #[oai(path = "/leads", method = "get", operation_id = "list_leads")]
    #[allow(clippy::too_many_arguments)]
    async fn list_leads(
        &self,
        crm: Data<&CrmService>,
        caller: Caller,
        stage: Query<Option<CrmLeadStageDto>>,
        owner: Query<Option<String>>,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
        sort: Query<Option<Vec<CrmLeadSort>>>,
    ) -> ApiResult<Json<ListResult<CrmLeadResponse>>> {
        let filter = LeadFilter {
            stage: stage.0.map(Into::into),
            owner: owner.0,
        };
        let query = paged(limit.0, offset.0).sorted(sorts(sort.0));
        let page = query.page;
        let listed = crm.0.list_leads(&caller, filter, query).await?;
        Ok(Json(ListResult::new(listed, page)))
    }
}

fn window(due: CrmDueDto) -> DueWindow {
    match due {
        CrmDueDto::Today => DueWindow::Today,
        CrmDueDto::Overdue => DueWindow::Overdue,
        CrmDueDto::TodayOrOverdue => DueWindow::TodayOrOverdue,
        CrmDueDto::Upcoming => DueWindow::Upcoming,
    }
}

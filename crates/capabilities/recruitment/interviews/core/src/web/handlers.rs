use super::models::{
    InterviewResponse, InterviewSort, InterviewStatusDto, RecordOutcomeRequest,
    ScheduleInterviewRequest, SlotRequest, parse_time, parse_uuid,
};
use crate::application::{InterviewFilter, InterviewListing, InterviewService};
use crate::domain::{
    CancelInterview, InterviewId, RecordOutcome, RescheduleInterview, ScheduleInterview,
};
use app_error::AppError;
use app_web::{ApiResult, Caller, ListResult, WithETag, if_match_version, paged, sorts};
use poem::web::Data;
use poem_openapi::{
    OpenApi, Tags,
    param::{Header, Path, Query},
    payload::Json,
};

type InterviewResult = WithETag<InterviewResponse>;

#[derive(Tags)]
enum ApiTag {
    Interviews,
}

fn interview_id(raw: &str) -> ApiResult<InterviewId> {
    raw.parse()
        .map_err(|_| AppError::validation("invalid interview id").into())
}

fn tagged(interview: InterviewListing) -> InterviewResult {
    let version = interview.interview.version;
    InterviewResult::new(interview.into(), version)
}

fn optional_uuid(field: &str, raw: Option<String>) -> ApiResult<Option<uuid::Uuid>> {
    raw.map(|r| parse_uuid(field, &r)).transpose()
}

/// Unit struct so `dump-spec` can build the spec without a database.
#[derive(Default)]
pub struct InterviewsEndpoints;

#[OpenApi(prefix_path = "/interviews", tag = "ApiTag::Interviews")]
impl InterviewsEndpoints {
    /// Schedule an interview for a pipeline application: its kind (phone, video,
    /// onsite, technical, final), time, duration, interviewers and location. The
    /// application must exist and be neither placed nor rejected.
    #[oai(path = "/", method = "post", operation_id = "schedule_interview")]
    async fn schedule(
        &self,
        interviews: Data<&InterviewService>,
        caller: Caller,
        body: Json<ScheduleInterviewRequest>,
    ) -> ApiResult<InterviewResult> {
        let application_id = parse_uuid("applicationId", &body.0.application_id)?;
        let slot = body.0.slot.into_slot()?;
        let interview = interviews
            .0
            .schedule(
                &caller,
                ScheduleInterview {
                    application_id,
                    slot,
                },
            )
            .await?;
        Ok(tagged(interview))
    }

    /// Fetch an interview by id, with its candidate, job, outcome and feedback.
    /// The response carries its version in the `ETag` header (and body), which a
    /// later change must send back in `If-Match`.
    #[oai(path = "/:id", method = "get", operation_id = "get_interview")]
    async fn get(
        &self,
        interviews: Data<&InterviewService>,
        caller: Caller,
        id: Path<String>,
    ) -> ApiResult<InterviewResult> {
        let interview = interviews.0.get(&caller, interview_id(&id.0)?).await?;
        Ok(tagged(interview))
    }

    /// Move a scheduled interview: replaces its kind, time, duration,
    /// interviewers and location. Requires `If-Match`; a stale value is refused
    /// with `412`, and a completed or cancelled interview with `409`.
    #[oai(
        path = "/:id/slot",
        method = "put",
        operation_id = "reschedule_interview"
    )]
    async fn reschedule(
        &self,
        interviews: Data<&InterviewService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<SlotRequest>,
    ) -> ApiResult<InterviewResult> {
        let expected = if_match_version(if_match.0)?;
        let interview = interviews
            .0
            .reschedule(
                &caller,
                RescheduleInterview {
                    interview_id: interview_id(&id.0)?,
                    slot: body.0.into_slot()?,
                },
                expected,
            )
            .await?;
        Ok(tagged(interview))
    }

    /// Cancel a scheduled interview. Requires `If-Match`; a completed or already
    /// cancelled interview is refused with `409`.
    #[oai(
        path = "/:id/cancel",
        method = "post",
        operation_id = "cancel_interview"
    )]
    async fn cancel(
        &self,
        interviews: Data<&InterviewService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
    ) -> ApiResult<InterviewResult> {
        let expected = if_match_version(if_match.0)?;
        let interview = interviews
            .0
            .cancel(
                &caller,
                CancelInterview {
                    interview_id: interview_id(&id.0)?,
                },
                expected,
            )
            .await?;
        Ok(tagged(interview))
    }

    /// Record how an interview went (passed, rejected, on_hold) with the
    /// interviewers' feedback, completing it; recording again corrects both.
    /// Requires `If-Match`; a cancelled interview is refused with `409`.
    #[oai(
        path = "/:id/outcome",
        method = "put",
        operation_id = "record_interview_outcome"
    )]
    async fn record_outcome(
        &self,
        interviews: Data<&InterviewService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<RecordOutcomeRequest>,
    ) -> ApiResult<InterviewResult> {
        let expected = if_match_version(if_match.0)?;
        let interview = interviews
            .0
            .record_outcome(
                &caller,
                RecordOutcome {
                    interview_id: interview_id(&id.0)?,
                    outcome: body.0.outcome.into(),
                    feedback: body.0.feedback,
                },
                expected,
            )
            .await?;
        Ok(tagged(interview))
    }

    /// List interviews with their candidate and job, paginated, optionally
    /// narrowed to an application, candidate, job, status or a time window
    /// (`from` inclusive, `to` exclusive, RFC 3339). Soonest first unless `sort`
    /// says otherwise: repeat it to sort by several keys, `-` prefix for
    /// descending. Answers `unavailable` until the copies of pipeline,
    /// candidates and jobs have caught up.
    #[oai(path = "/", method = "get", operation_id = "list_interviews")]
    #[allow(clippy::too_many_arguments)]
    async fn list(
        &self,
        interviews: Data<&InterviewService>,
        caller: Caller,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
        sort: Query<Option<Vec<InterviewSort>>>,
        #[oai(name = "applicationId")] application_id: Query<Option<String>>,
        #[oai(name = "candidateId")] candidate_id: Query<Option<String>>,
        #[oai(name = "jobId")] job_id: Query<Option<String>>,
        status: Query<Option<InterviewStatusDto>>,
        from: Query<Option<String>>,
        to: Query<Option<String>>,
    ) -> ApiResult<Json<ListResult<InterviewResponse>>> {
        let filter = InterviewFilter {
            application_id: optional_uuid("applicationId", application_id.0)?,
            candidate_id: optional_uuid("candidateId", candidate_id.0)?,
            job_id: optional_uuid("jobId", job_id.0)?,
            status: status.0.map(Into::into),
            from: from.0.map(|t| parse_time("from", &t)).transpose()?,
            to: to.0.map(|t| parse_time("to", &t)).transpose()?,
        };
        let query = paged(limit.0, offset.0).sorted(sorts(sort.0));
        let page = query.page;
        let listed = interviews.0.list(&caller, query, filter).await?;
        Ok(Json(ListResult::new(listed, page)))
    }
}

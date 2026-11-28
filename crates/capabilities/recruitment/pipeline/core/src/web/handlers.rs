use super::models::{
    ApplicationResponse, ApplicationSort, CreateApplicationRequest, MoveApplicationRequest,
    StageDto,
};
use crate::application::{ApplicationFilter, ApplicationListing, ApplicationService};
use crate::domain::{ApplicationId, CreateApplication, MoveApplication};
use app_error::AppError;
use app_web::{ApiResult, Caller, ListResult, WithETag, if_match_version, paged, sorts};
use poem::web::Data;
use poem_openapi::{
    OpenApi, Tags,
    param::{Header, Path, Query},
    payload::Json,
};
use uuid::Uuid;

type ApplicationResult = WithETag<ApplicationResponse>;

#[derive(Tags)]
enum ApiTag {
    Pipeline,
}

fn application_id(raw: &str) -> ApiResult<ApplicationId> {
    raw.parse()
        .map_err(|_| AppError::validation("invalid application id").into())
}

fn uuid_field(path: &str, raw: &str) -> ApiResult<Uuid> {
    raw.parse()
        .map_err(|_| AppError::invalid_field(path, format!("invalid {path}")).into())
}

fn tagged(listing: ApplicationListing) -> ApplicationResult {
    let version = listing.application.version;
    ApplicationResult::new(listing.into(), version)
}

/// Unit struct so `dump-spec` can build the spec without a database.
#[derive(Default)]
pub struct PipelineEndpoints;

#[OpenApi(prefix_path = "/pipeline/applications", tag = "ApiTag::Pipeline")]
impl PipelineEndpoints {
    /// Put a candidate forward for a job: an application at `stage` (default
    /// `sourced`). An `offer` or `placed` stage needs the offered yearly
    /// `salary`. A candidate has at most one application per job: a second is
    /// refused with `409`.
    #[oai(path = "/", method = "post", operation_id = "create_application")]
    async fn create(
        &self,
        pipeline: Data<&ApplicationService>,
        caller: Caller,
        body: Json<CreateApplicationRequest>,
    ) -> ApiResult<ApplicationResult> {
        let body = body.0;
        let cmd = CreateApplication {
            candidate_id: uuid_field("candidateId", &body.candidate_id)?,
            job_id: uuid_field("jobId", &body.job_id)?,
            stage: body.stage.into(),
            salary: body.salary,
        };
        Ok(tagged(pipeline.0.create(&caller, cmd).await?))
    }

    /// Fetch an application by id, with its candidate's name and job's title.
    /// The response carries its version in the `ETag` header (and body), which
    /// a later move must send back in `If-Match`.
    #[oai(path = "/:id", method = "get", operation_id = "get_application")]
    async fn get(
        &self,
        pipeline: Data<&ApplicationService>,
        caller: Caller,
        id: Path<String>,
    ) -> ApiResult<ApplicationResult> {
        Ok(tagged(
            pipeline.0.get(&caller, application_id(&id.0)?).await?,
        ))
    }

    /// Move an application to another stage (`sourced`, `screened`,
    /// `submitted`, `interviewing`, `offer`, `placed`, `rejected`). Moving to
    /// `offer` needs the offered yearly `salary` unless one is already set; a
    /// `placed` application can't move again. Requires `If-Match` with the
    /// version last read; a stale value is refused with `412` and changes nothing.
    #[oai(path = "/:id/stage", method = "put", operation_id = "move_application")]
    async fn move_to(
        &self,
        pipeline: Data<&ApplicationService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<MoveApplicationRequest>,
    ) -> ApiResult<ApplicationResult> {
        let expected = if_match_version(if_match.0)?;
        let cmd = MoveApplication {
            application_id: application_id(&id.0)?,
            stage: body.0.stage.into(),
            salary: body.0.salary,
        };
        Ok(tagged(pipeline.0.move_to(&caller, cmd, expected).await?))
    }

    /// List applications with their candidate's name and job's title,
    /// paginated, optionally narrowed to one job, one candidate or one stage.
    /// Most-recent first unless `sort` says otherwise: repeat it to sort by
    /// several keys, `-` prefix for descending. Answers `unavailable` until the
    /// copies of candidates and jobs have caught up.
    #[oai(path = "/", method = "get", operation_id = "list_applications")]
    #[allow(clippy::too_many_arguments)]
    async fn list(
        &self,
        pipeline: Data<&ApplicationService>,
        caller: Caller,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
        sort: Query<Option<Vec<ApplicationSort>>>,
        #[oai(name = "jobId")] job_id: Query<Option<String>>,
        #[oai(name = "candidateId")] candidate_id: Query<Option<String>>,
        stage: Query<Option<StageDto>>,
    ) -> ApiResult<Json<ListResult<ApplicationResponse>>> {
        let filter = ApplicationFilter {
            job_id: job_id.0.map(|r| uuid_field("jobId", &r)).transpose()?,
            candidate_id: candidate_id
                .0
                .map(|r| uuid_field("candidateId", &r))
                .transpose()?,
            stage: stage.0.map(Into::into),
        };
        let query = paged(limit.0, offset.0).sorted(sorts(sort.0));
        let page = query.page;
        let listed = pipeline.0.list(&caller, query, filter).await?;
        Ok(Json(ListResult::new(listed, page)))
    }
}

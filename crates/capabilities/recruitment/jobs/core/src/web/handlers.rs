use super::models::{JobRequest, JobResponse, JobSort, JobStatusDto};
use crate::application::{JobFilter, JobListing, JobService};
use crate::domain::{JobId, OpenJob, UpdateJob};
use app_error::AppError;
use app_web::{ApiResult, Caller, ListResult, WithETag, if_match_version, paged, sorts};
use poem::web::Data;
use poem_openapi::{
    OpenApi, Tags,
    param::{Header, Path, Query},
    payload::Json,
};

type JobResult = WithETag<JobResponse>;

#[derive(Tags)]
enum ApiTag {
    Jobs,
}

fn job_id(raw: &str) -> ApiResult<JobId> {
    raw.parse()
        .map_err(|_| AppError::validation("invalid job id").into())
}

fn tagged(job: JobListing) -> JobResult {
    let version = job.job.version;
    JobResult::new(job.into(), version)
}

/// Unit struct so `dump-spec` can build the spec without a database.
#[derive(Default)]
pub struct JobsEndpoints;

#[OpenApi(prefix_path = "/jobs", tag = "ApiTag::Jobs")]
impl JobsEndpoints {
    /// Open a job requisition for a client: the role's title, required skills,
    /// yearly salary band, location and workplace. Status defaults to `open`.
    #[oai(path = "/", method = "post", operation_id = "open_job")]
    async fn open(
        &self,
        jobs: Data<&JobService>,
        caller: Caller,
        body: Json<JobRequest>,
    ) -> ApiResult<JobResult> {
        let details = body.0.into_details()?;
        let job = jobs.0.open(&caller, OpenJob { details }).await?;
        Ok(tagged(job))
    }

    /// Fetch a job requisition by id, with its client's name. The response
    /// carries its version in the `ETag` header (and body), which a later
    /// update must send back in `If-Match`.
    #[oai(path = "/:id", method = "get", operation_id = "get_job")]
    async fn get(
        &self,
        jobs: Data<&JobService>,
        caller: Caller,
        id: Path<String>,
    ) -> ApiResult<JobResult> {
        let job = jobs.0.get(&caller, job_id(&id.0)?).await?;
        Ok(tagged(job))
    }

    /// Update a job requisition: replaces its client, title, description,
    /// skills, salary band, location, workplace and status (`open`, `on_hold`,
    /// `filled`, `closed`) with those given. Requires `If-Match` with the
    /// version last read; a stale value is refused with `412` and changes nothing.
    #[oai(path = "/:id", method = "put", operation_id = "update_job")]
    async fn update(
        &self,
        jobs: Data<&JobService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<JobRequest>,
    ) -> ApiResult<JobResult> {
        let expected = if_match_version(if_match.0)?;
        let job = jobs
            .0
            .update(
                &caller,
                UpdateJob {
                    job_id: job_id(&id.0)?,
                    details: body.0.into_details()?,
                },
                expected,
            )
            .await?;
        Ok(tagged(job))
    }

    /// List job requisitions with their client's name, paginated, optionally
    /// narrowed to one client, one status or a required skill (exact, ignoring
    /// case). Most-recent first unless `sort` says otherwise: repeat it to sort
    /// by several keys, `-` prefix for descending. Answers `unavailable` until
    /// the copy of clients has caught up.
    #[oai(path = "/", method = "get", operation_id = "list_jobs")]
    #[allow(clippy::too_many_arguments)]
    async fn list(
        &self,
        jobs: Data<&JobService>,
        caller: Caller,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
        sort: Query<Option<Vec<JobSort>>>,
        #[oai(name = "clientId")] client_id: Query<Option<String>>,
        status: Query<Option<JobStatusDto>>,
        skill: Query<Option<String>>,
    ) -> ApiResult<Json<ListResult<JobResponse>>> {
        let client_id = client_id
            .0
            .map(|raw| {
                raw.parse()
                    .map_err(|_| AppError::invalid_field("clientId", "invalid client id"))
            })
            .transpose()?;
        let filter = JobFilter {
            client_id,
            status: status.0.map(Into::into),
            skill: skill.0,
        };
        let query = paged(limit.0, offset.0).sorted(sorts(sort.0));
        let page = query.page;
        let listed = jobs.0.list(&caller, query, filter).await?;
        Ok(Json(ListResult::new(listed, page)))
    }
}

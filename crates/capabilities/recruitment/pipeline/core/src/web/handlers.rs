use super::models::{
    ApplicationResponse, ApplicationSort, CreateApplicationRequest,
    RenameApplicationRequest,
};
use crate::application::{ApplicationService, Versioned};
use crate::domain::{Application, ApplicationId, CreateApplication, RenameApplication};
use app_error::AppError;
use app_web::{ApiResult, Caller, ListResult, WithETag, if_match_version, paged, sorts};
use poem::web::Data;
use poem_openapi::{
    OpenApi, Tags,
    param::{Header, Path, Query},
    payload::Json,
};

type ApplicationResult = WithETag<ApplicationResponse>;

#[derive(Tags)]
enum ApiTag {
    Pipeline,
}

fn application_id(raw: &str) -> ApiResult<ApplicationId> {
    raw.parse()
        .map_err(|_| AppError::validation("invalid application id").into())
}

fn tagged(application: Versioned<Application>) -> ApplicationResult {
    let version = application.version;
    ApplicationResult::new(application.into(), version)
}

/// Unit struct so `dump-spec` can build the spec without a database.
#[derive(Default)]
pub struct PipelineEndpoints;

#[OpenApi(prefix_path = "/pipeline", tag = "ApiTag::Pipeline")]
impl PipelineEndpoints {
    /// Create a application.
    #[oai(path = "/", method = "post", operation_id = "create_application")]
    async fn create(
        &self,
        pipeline: Data<&ApplicationService>,
        caller: Caller,
        body: Json<CreateApplicationRequest>,
    ) -> ApiResult<ApplicationResult> {
        let application = pipeline
            .0
            .create(&caller, CreateApplication { name: body.0.name })
            .await?;
        Ok(tagged(application))
    }

    /// Fetch a application by id. The response carries its version in the `ETag`
    /// header (and body) — the token a later rename must send back in `If-Match`.
    #[oai(path = "/:id", method = "get", operation_id = "get_application")]
    async fn get(
        &self,
        pipeline: Data<&ApplicationService>,
        caller: Caller,
        id: Path<String>,
    ) -> ApiResult<ApplicationResult> {
        let application = pipeline.0.get(&caller, application_id(&id.0)?).await?;
        Ok(tagged(application))
    }

    /// Rename a application. Requires `If-Match` with the version the client last
    /// read; a stale value is refused with `412` and changes nothing.
    #[oai(path = "/:id", method = "patch", operation_id = "rename_application")]
    async fn rename(
        &self,
        pipeline: Data<&ApplicationService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<RenameApplicationRequest>,
    ) -> ApiResult<ApplicationResult> {
        let expected = if_match_version(if_match.0)?;
        let application = pipeline
            .0
            .rename(
                &caller,
                RenameApplication {
                    application_id: application_id(&id.0)?,
                    name: body.0.name,
                },
                expected,
            )
            .await?;
        Ok(tagged(application))
    }

    /// List pipeline, paginated. Most-recent first unless `sort` says otherwise:
    /// repeat it to sort by several keys, `-` prefix for descending.
    #[oai(path = "/", method = "get", operation_id = "list_pipeline")]
    async fn list(
        &self,
        pipeline: Data<&ApplicationService>,
        caller: Caller,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
        sort: Query<Option<Vec<ApplicationSort>>>,
    ) -> ApiResult<Json<ListResult<ApplicationResponse>>> {
        let query = paged(limit.0, offset.0).sorted(sorts(sort.0));
        let page = query.page;
        let listed = pipeline.0.list(&caller, query).await?;
        Ok(Json(ListResult::new(listed, page)))
    }
}

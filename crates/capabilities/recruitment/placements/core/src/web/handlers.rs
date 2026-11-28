use super::models::{
    PlacementResponse, PlacementSort, PlacementStatusDto, RevenueReportResponse,
    UpdatePlacementRequest, date,
};
use crate::application::{PlacementFilter, PlacementListing, PlacementService};
use crate::domain::{PlacementId, UpdatePlacement};
use app_error::AppError;
use app_web::{ApiResult, Caller, ListResult, WithETag, if_match_version, paged, sorts};
use chrono::NaiveDate;
use poem::web::Data;
use poem_openapi::{
    OpenApi, Tags,
    param::{Header, Path, Query},
    payload::Json,
};

type PlacementResult = WithETag<PlacementResponse>;

#[derive(Tags)]
enum ApiTag {
    Placements,
}

fn placement_id(raw: &str) -> ApiResult<PlacementId> {
    raw.parse()
        .map_err(|_| AppError::not_found("placement").into())
}

fn tagged(listing: PlacementListing) -> PlacementResult {
    let version = listing.placement.version;
    PlacementResult::new(listing.into(), version)
}

fn optional_date(raw: Option<String>, path: &str) -> ApiResult<Option<NaiveDate>> {
    raw.map(|raw| date(&raw, path)).transpose()
}

/// Unit struct so `dump-spec` can build the spec without a database.
#[derive(Default)]
pub struct PlacementsEndpoints;

#[OpenApi(prefix_path = "/placements", tag = "ApiTag::Placements")]
impl PlacementsEndpoints {
    /// Fetch a placement (a candidate placed in a job, made when the pipeline
    /// moves an application to `placed`) by id, with its salary, fee and
    /// guarantee. The `ETag` header (and body `version`) is the token an
    /// update must send back in `If-Match`.
    #[oai(path = "/:id", method = "get", operation_id = "get_placement")]
    async fn get(
        &self,
        placements: Data<&PlacementService>,
        caller: Caller,
        id: Path<String>,
    ) -> ApiResult<PlacementResult> {
        let placement = placements.0.get(&caller, placement_id(&id.0)?).await?;
        Ok(tagged(placement))
    }

    /// Update a placement's follow-up: its start date, guarantee days and
    /// status (`placed`, `started` once the hire has a start date, or
    /// `fell_through`, which drops its fee from revenue). The salary and fee
    /// are fixed when placed. Requires `If-Match` with the version last read;
    /// a stale value is refused with `412` and changes nothing.
    #[oai(path = "/:id", method = "put", operation_id = "update_placement")]
    async fn update(
        &self,
        placements: Data<&PlacementService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<UpdatePlacementRequest>,
    ) -> ApiResult<PlacementResult> {
        let expected = if_match_version(if_match.0)?;
        let placement = placements
            .0
            .update(
                &caller,
                UpdatePlacement {
                    placement_id: placement_id(&id.0)?,
                    follow_up: body.0.into_follow_up()?,
                },
                expected,
            )
            .await?;
        Ok(tagged(placement))
    }

    /// List placements with their candidate's name, job title and client's
    /// name, paginated, optionally narrowed to one client, one status, or
    /// those placed between `from` and `to` (inclusive, `YYYY-MM-DD`). Most
    /// recently placed first unless `sort` says otherwise: repeat it to sort by
    /// several keys, `-` prefix for descending. Answers `unavailable` until the
    /// copies of candidates, jobs and clients have caught up.
    #[oai(path = "/", method = "get", operation_id = "list_placements")]
    #[allow(clippy::too_many_arguments)]
    async fn list(
        &self,
        placements: Data<&PlacementService>,
        caller: Caller,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
        sort: Query<Option<Vec<PlacementSort>>>,
        #[oai(name = "clientId")] client_id: Query<Option<String>>,
        status: Query<Option<PlacementStatusDto>>,
        from: Query<Option<String>>,
        to: Query<Option<String>>,
    ) -> ApiResult<Json<ListResult<PlacementResponse>>> {
        let client_id = client_id
            .0
            .map(|raw| {
                raw.parse()
                    .map_err(|_| AppError::invalid_field("clientId", "invalid client id"))
            })
            .transpose()?;
        let filter = PlacementFilter {
            client_id,
            status: status.0.map(Into::into),
            from: optional_date(from.0, "from")?,
            to: optional_date(to.0, "to")?,
        };
        let query = paged(limit.0, offset.0).sorted(sorts(sort.0));
        let page = query.page;
        let listed = placements.0.list(&caller, query, filter).await?;
        Ok(Json(ListResult::new(listed, page)))
    }

    /// The agency's placement revenue: the count and summed fees of placements
    /// not fallen through, placed between `from` and `to` (inclusive,
    /// `YYYY-MM-DD`, each optional), in total, by month and by client.
    #[oai(path = "/revenue", method = "get", operation_id = "placement_revenue")]
    async fn revenue(
        &self,
        placements: Data<&PlacementService>,
        caller: Caller,
        from: Query<Option<String>>,
        to: Query<Option<String>>,
    ) -> ApiResult<Json<RevenueReportResponse>> {
        let report = placements
            .0
            .revenue(
                &caller,
                optional_date(from.0, "from")?,
                optional_date(to.0, "to")?,
            )
            .await?;
        Ok(Json(report.into()))
    }
}

use super::models::{
    CandidateProfileRequest, CandidateResponse, CandidateSort, CandidateStatus, RemotePreference,
    Seniority,
};
use crate::application::{CandidateFilter, CandidateService, Versioned};
use crate::domain::{Candidate, CandidateId, RegisterCandidate, UpdateCandidate};
use app_error::AppError;
use app_web::{ApiResult, Caller, ListResult, WithETag, if_match_version, paged, sorts};
use poem::web::Data;
use poem_openapi::{
    OpenApi, Tags,
    param::{Header, Path, Query},
    payload::Json,
};

type CandidateResult = WithETag<CandidateResponse>;

#[derive(Tags)]
enum ApiTag {
    Candidates,
}

fn candidate_id(raw: &str) -> ApiResult<CandidateId> {
    raw.parse()
        .map_err(|_| AppError::validation("invalid candidate id").into())
}

fn tagged(candidate: Versioned<Candidate>) -> CandidateResult {
    let version = candidate.version;
    CandidateResult::new(candidate.into(), version)
}

/// Unit struct so `dump-spec` can build the spec without a database.
#[derive(Default)]
pub struct CandidatesEndpoints;

#[OpenApi(prefix_path = "/candidates", tag = "ApiTag::Candidates")]
impl CandidatesEndpoints {
    /// Register a candidate in the talent pool with their profile: name, optional
    /// email, skills, seniority, location, remote preference, yearly salary
    /// expectation, status and private notes.
    #[oai(path = "/", method = "post", operation_id = "register_candidate")]
    async fn register(
        &self,
        candidates: Data<&CandidateService>,
        caller: Caller,
        body: Json<CandidateProfileRequest>,
    ) -> ApiResult<CandidateResult> {
        let candidate = candidates
            .0
            .register(
                &caller,
                RegisterCandidate {
                    profile: body.0.into(),
                },
            )
            .await?;
        Ok(tagged(candidate))
    }

    /// Fetch a candidate's profile by id. The response carries its version in the
    /// `ETag` header (and body): the token a later edit must send back in `If-Match`.
    #[oai(path = "/:id", method = "get", operation_id = "get_candidate")]
    async fn get(
        &self,
        candidates: Data<&CandidateService>,
        caller: Caller,
        id: Path<String>,
    ) -> ApiResult<CandidateResult> {
        let candidate = candidates.0.get(&caller, candidate_id(&id.0)?).await?;
        Ok(tagged(candidate))
    }

    /// Edit a candidate: replaces their whole profile (send every field, changed or
    /// not), e.g. to change their status or skills. Requires `If-Match` with the
    /// version last read; a stale one is refused with `412` and changes nothing.
    #[oai(path = "/:id", method = "put", operation_id = "update_candidate")]
    async fn update(
        &self,
        candidates: Data<&CandidateService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<CandidateProfileRequest>,
    ) -> ApiResult<CandidateResult> {
        let expected = if_match_version(if_match.0)?;
        let candidate = candidates
            .0
            .update(
                &caller,
                UpdateCandidate {
                    candidate_id: candidate_id(&id.0)?,
                    profile: body.0.into(),
                },
                expected,
            )
            .await?;
        Ok(tagged(candidate))
    }

    /// List the talent pool, paginated, most recently registered first unless
    /// `sort` says otherwise (repeat it for several keys, `-` prefix for
    /// descending). Narrow it by `status`, `seniority`, `remotePreference`, a
    /// `skill` the candidate has (exact, ignoring case) and `q`, text found in
    /// the name, email or location.
    #[allow(clippy::too_many_arguments)]
    #[oai(path = "/", method = "get", operation_id = "list_candidates")]
    async fn list(
        &self,
        candidates: Data<&CandidateService>,
        caller: Caller,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
        sort: Query<Option<Vec<CandidateSort>>>,
        status: Query<Option<CandidateStatus>>,
        seniority: Query<Option<Seniority>>,
        #[oai(name = "remotePreference")] remote_preference: Query<Option<RemotePreference>>,
        skill: Query<Option<String>>,
        q: Query<Option<String>>,
    ) -> ApiResult<Json<ListResult<CandidateResponse>>> {
        let query = paged(limit.0, offset.0).sorted(sorts(sort.0));
        let page = query.page;
        let filter = CandidateFilter {
            status: status.0.map(Into::into),
            seniority: seniority.0.map(Into::into),
            remote_preference: remote_preference.0.map(Into::into),
            skill: skill.0,
            text: q.0,
        };
        let listed = candidates.0.list(&caller, query, filter).await?;
        Ok(Json(ListResult::new(listed, page)))
    }
}

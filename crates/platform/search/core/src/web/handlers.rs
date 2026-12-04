use super::models::{SearchEntry, SearchResults};
use crate::application::SearchService;
use app_web::{ApiResult, Caller};
use poem::web::Data;
use poem_openapi::{OpenApi, Tags, param::Query, payload::Json};

#[derive(Tags)]
enum ApiTag {
    Search,
}

/// Unit struct so `dump-spec` can build the spec without a database.
#[derive(Default)]
pub struct SearchEndpoints;

#[OpenApi(prefix_path = "/search", tag = "ApiTag::Search")]
impl SearchEndpoints {
    /// Find records the caller may see, in every app, by part of a title, a name or what they
    /// are about: resolves a name to its record's id and route. `q` needs at least 2
    /// characters, else nothing is found. Best matches first: exact and prefix matches on the
    /// title, then by similarity of spelling, words and meaning, then the most recent; at most
    /// 5 of each concept and 20 in all.
    #[oai(path = "/", method = "get", operation_id = "search_everything")]
    async fn search(
        &self,
        search: Data<&SearchService>,
        caller: Caller,
        q: Query<String>,
    ) -> ApiResult<Json<SearchResults>> {
        let found = search.0.search(&caller, &q.0).await?;
        Ok(Json(SearchResults {
            entries: found.into_iter().map(SearchEntry::from).collect(),
        }))
    }
}

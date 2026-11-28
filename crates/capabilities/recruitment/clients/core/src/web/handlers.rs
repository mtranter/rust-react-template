use super::models::{ClientMatchResponse, ClientRequest, ClientResponse, ClientSort};
use crate::application::{ClientService, PageRequest, Versioned};
use crate::domain::{Client, ClientId, CreateClient, UpdateClient};
use app_error::AppError;
use app_web::{ApiResult, Caller, ListResult, WithETag, if_match_version, paged, sorts};
use poem::web::Data;
use poem_openapi::{
    OpenApi, Tags,
    param::{Header, Path, Query},
    payload::Json,
};

type ClientResult = WithETag<ClientResponse>;

#[derive(Tags)]
enum ApiTag {
    Clients,
}

fn client_id(raw: &str) -> ApiResult<ClientId> {
    raw.parse()
        .map_err(|_| AppError::validation("invalid client id").into())
}

fn tagged(client: Versioned<Client>) -> ClientResult {
    let version = client.version;
    ClientResult::new(client.into(), version)
}

/// Unit struct so `dump-spec` can build the spec without a database.
#[derive(Default)]
pub struct ClientsEndpoints;

#[OpenApi(prefix_path = "/clients", tag = "ApiTag::Clients")]
impl ClientsEndpoints {
    /// Create a client: a hiring company the agency recruits for, with its
    /// placement fee and its contacts.
    #[oai(path = "/", method = "post", operation_id = "create_client")]
    async fn create(
        &self,
        clients: Data<&ClientService>,
        caller: Caller,
        body: Json<ClientRequest>,
    ) -> ApiResult<ClientResult> {
        let client = clients
            .0
            .create(
                &caller,
                CreateClient {
                    details: body.0.into_details()?,
                },
            )
            .await?;
        Ok(tagged(client))
    }

    /// Fetch a client by id. The response carries its version in the `ETag`
    /// header (and body), the token a later update must send back in `If-Match`.
    #[oai(path = "/:id", method = "get", operation_id = "get_client")]
    async fn get(
        &self,
        clients: Data<&ClientService>,
        caller: Caller,
        id: Path<String>,
    ) -> ApiResult<ClientResult> {
        let client = clients.0.get(&caller, client_id(&id.0)?).await?;
        Ok(tagged(client))
    }

    /// Update a client: replaces its name, industry, website, fee, notes and
    /// contacts with those given. Requires `If-Match` with the version last
    /// read; a stale value is refused with `412` and changes nothing.
    #[oai(path = "/:id", method = "put", operation_id = "update_client")]
    async fn update(
        &self,
        clients: Data<&ClientService>,
        caller: Caller,
        id: Path<String>,
        #[oai(name = "If-Match")] if_match: Header<Option<String>>,
        body: Json<ClientRequest>,
    ) -> ApiResult<ClientResult> {
        let expected = if_match_version(if_match.0)?;
        let client = clients
            .0
            .update(
                &caller,
                UpdateClient {
                    client_id: client_id(&id.0)?,
                    details: body.0.into_details()?,
                },
                expected,
            )
            .await?;
        Ok(tagged(client))
    }

    /// List clients (hiring companies) with their fees and contacts, paginated. Most-recent first unless `sort` says otherwise:
    /// repeat it to sort by several keys, `-` prefix for descending.
    #[oai(path = "/", method = "get", operation_id = "list_clients")]
    async fn list(
        &self,
        clients: Data<&ClientService>,
        caller: Caller,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
        sort: Query<Option<Vec<ClientSort>>>,
    ) -> ApiResult<Json<ListResult<ClientResponse>>> {
        let query = paged(limit.0, offset.0).sorted(sorts(sort.0));
        let page = query.page;
        let listed = clients.0.list(&caller, query).await?;
        Ok(Json(ListResult::new(listed, page)))
    }

    /// Search clients by name: those whose name starts with `name`, ignoring
    /// case, in name order, paginated. Served from a copy kept from clients'
    /// events, so a write shows here only once the worker has delivered it;
    /// answers `unavailable` until the copy has caught up.
    #[oai(path = "/search", method = "get", operation_id = "search_clients")]
    async fn search(
        &self,
        clients: Data<&ClientService>,
        caller: Caller,
        name: Query<String>,
        limit: Query<Option<i64>>,
        offset: Query<Option<i64>>,
    ) -> ApiResult<Json<ListResult<ClientMatchResponse>>> {
        let page = PageRequest::new(limit.0, offset.0);
        let found = clients.0.search(&caller, &name.0, page).await?;
        Ok(Json(ListResult::new(found, Some(page))))
    }
}

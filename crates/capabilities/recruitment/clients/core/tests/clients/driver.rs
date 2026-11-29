//! The only place in these tests that knows the transport (ADR 0004).

use app_authz::{Authorizer, Rows};
use app_db::{Clause, Columns, Worker};
use app_domain::{FixedClock, seed_time};
use app_events::{Event, EventPayload, NoContext, PayloadOf};
use app_module::Context;
use app_persistence::Version;
use app_test_db::Template;
use app_web::testing::{Call, Page, Refused, TestApi};
use app_web::{Accept, JwtVerifier, json_newtype};
use clients::{Client, ClientsEndpoints, seed};
use clients_api::events::v1;
use poem::EndpointExt;
use serde_json::json;
use sqlx::{PgPool, QueryBuilder};
use std::fmt::Display;
use std::sync::{Arc, Mutex};

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    /// A rule was broken: the paths of the inputs at fault, if it names any.
    Invalid(Vec<String>),
    /// The request couldn't be parsed.
    Malformed,
    NotSignedIn,
    /// Signed in, but the policies don't allow it.
    Forbidden,
    NotFound,
    PreconditionRequired,
    Stale,
    /// The search copy hasn't caught up with what clients had published yet.
    Unavailable,
}

impl Refusal {
    pub fn invalid<const N: usize>(fields: [&str; N]) -> Self {
        Refusal::Invalid(fields.map(String::from).to_vec())
    }
}

impl From<Refused> for Refusal {
    fn from(refused: Refused) -> Self {
        match refused.code.as_str() {
            "validation_error" => Refusal::Invalid(refused.paths),
            "malformed_request" => Refusal::Malformed,
            "unauthorized" => Refusal::NotSignedIn,
            "forbidden" => Refusal::Forbidden,
            "not_found" => Refusal::NotFound,
            "precondition_required" => Refusal::PreconditionRequired,
            "precondition_failed" => Refusal::Stale,
            "unavailable" => Refusal::Unavailable,
            other => panic!("unexpected error code {other}"),
        }
    }
}

pub type Outcome<T> = Result<T, Refusal>;

json_newtype!(pub ClientJson);

impl From<Client> for ClientJson {
    /// Version `1`: seeded and freshly-created clients are always at it.
    fn from(w: Client) -> Self {
        Self(json!({
            "id": w.id().to_string(),
            "name": w.name(),
            "industry": w.industry(),
            "website": w.website(),
            "feeBasisPoints": w.fee_basis_points(),
            "status": w.status().as_str(),
            "owner": w.owner(),
            "notes": w.notes(),
            "contacts": w.contacts().iter().map(|c| json!({
                "id": c.id().to_string(),
                "name": c.name(),
                "title": c.title(),
                "email": c.email(),
                "phone": c.phone(),
            })).collect::<Vec<_>>(),
            "createdAt": w.created_at().to_rfc3339(),
            "version": "1",
        }))
    }
}

/// What a clients event carries about `client`.
pub fn announced(client: &Client) -> EventPayload<v1::Client, NoContext> {
    EventPayload::new(v1::Client {
        id: client.id().as_uuid(),
        name: client.name().to_string(),
        industry: client.industry().map(Into::into),
        fee_basis_points: client.fee_basis_points(),
        status: client.status().as_str().into(),
        owner: client.owner().map(Into::into),
        contacts: client
            .contacts()
            .iter()
            .map(|c| v1::Contact {
                id: c.id().as_uuid(),
                name: c.name().into(),
                title: c.title().map(Into::into),
            })
            .collect(),
    })
}

pub type ClientsPage = Page<ClientJson>;

json_newtype!(pub ClientMatchJson);

impl From<Client> for ClientMatchJson {
    fn from(w: Client) -> Self {
        Self(json!({ "id": w.id().to_string(), "name": w.name() }))
    }
}

pub type MatchesPage = Page<ClientMatchJson>;

/// The role every signed-in user has (ADR 0040), which clients' default grants name.
pub const USER: &str = "user";

pub struct Clients {
    api: TestApi,
    ctx: Context,
    worker: Worker,
    seeded_through: i64,
    verifier: JwtVerifier,
    /// The token later requests present, if any.
    caller: Mutex<Option<String>>,
}

impl Clients {
    pub async fn seeded(pool: PgPool) -> Self {
        // Fixed after the seeds, so what a test creates is the newest.
        let clock = Arc::new(FixedClock::new(seed_time(24 * 60)));
        let policies = clients::policies().build().expect("clients' policies load");
        let authorizer = Authorizer::from_policies(&[policies]).expect("clients' policies compile");
        let ctx = Context::new(pool, clock.clone()).with_authorizer(Arc::new(authorizer));
        let verifier = JwtVerifier::new("test-secret");
        let api = TestApi::new(ClientsEndpoints, ctx.idempotency(), |app| {
            app.accept(clients::provider(&ctx))
                .data(verifier.clone())
                .data(ctx.authorizer())
        });
        // Registered after the seeds, so the search copy starts from the backfill.
        let handlers = clients::handlers(&ctx);
        app_db::register_subscriptions(&ctx.pool(), clock.as_ref(), &handlers)
            .await
            .expect("register the search copy's subscription");
        let worker = ctx.worker(handlers);
        let seeded_through = worker.outbox_end().await.expect("read the outbox");
        let clients = Self {
            api,
            ctx,
            worker,
            seeded_through,
            verifier,
            caller: Mutex::new(None),
        };
        clients.sign_in_with_roles(&[USER]);
        clients
    }

    /// The rule set the endpoints are served under.
    pub fn authorizer(&self) -> Arc<Authorizer> {
        self.ctx.authorizer()
    }

    /// The ids of the stored clients `rows` holds, queried as the repository's
    /// list scopes it, through `C`'s columns.
    pub async fn ids_where<C: Columns>(&self, rows: Rows) -> Vec<uuid::Uuid> {
        let mut sql = QueryBuilder::new("SELECT id FROM clients.client");
        app_db::push_scope::<C>(&mut sql, Clause::Where, &rows);
        sql.build_query_scalar()
            .fetch_all(&self.ctx.pool())
            .await
            .expect("query the clients")
    }

    /// Later requests present a real token of a user holding `user` and
    /// `roles`, assigned in the rule set in force as `access` would. Every test
    /// starts signed in as a `user`.
    pub fn sign_in_with_roles(&self, roles: &[&str]) {
        self.ctx.authorizer().assign_in_memory("a-user", roles);
        let token = self.verifier.issue("a-user", 60).expect("issue token");
        *self.caller.lock().unwrap() = Some(token);
    }

    /// Later requests present no token.
    pub fn sign_out(&self) {
        *self.caller.lock().unwrap() = None;
    }

    fn signed<'c>(&self, call: Call<'c>) -> Call<'c> {
        match self.caller.lock().unwrap().as_ref() {
            Some(token) => call.bearer(token),
            None => call,
        }
    }

    /// Every `E` clients has announced to other modules, oldest first, with the
    /// version of the client each announces.
    pub async fn announced<E: Event>(&self) -> Vec<(Version, PayloadOf<E>)> {
        self.worker
            .published_after::<E>(self.seeded_through)
            .await
            .expect("read the outbox")
            .into_iter()
            .map(|event| (Version::from_i64(event.entity_version), event.data))
            .collect()
    }

    /// Delivers what clients has published to its search copy.
    pub async fn run_pending_events(&self) {
        self.worker
            .run_until_idle()
            .await
            .expect("the worker reaches the database");
    }

    pub async fn search(&self, name: &str) -> Outcome<MatchesPage> {
        self.signed(self.api.get("/api/clients/search"))
            .queries(&[("name", name.to_string())])
            .send()
            .await
    }

    pub async fn get(&self, id: impl Display) -> Outcome<ClientJson> {
        self.signed(self.api.get(format!("/api/clients/{id}")))
            .send()
            .await
    }

    pub async fn list(&self) -> ClientsPage {
        self.list_with(&[])
            .await
            .expect("listing clients never fails")
    }

    /// `sort` keys as the API names them, `-` prefix for descending.
    pub async fn list_sorted(&self, sort: &[&str]) -> Outcome<ClientsPage> {
        let query: Vec<_> = sort.iter().map(|key| ("sort", key.to_string())).collect();
        self.list_with(&query).await
    }

    async fn list_with(&self, query: &[(&str, String)]) -> Outcome<ClientsPage> {
        self.signed(self.api.get("/api/clients").queries(query))
            .send()
            .await
    }

    /// A prospect at a 20% fee with no contacts.
    pub async fn create(&self, name: &str) -> Outcome<ClientJson> {
        self.create_with(json!({ "name": name, "feeBasisPoints": 2000 }))
            .await
    }

    pub async fn create_with(&self, body: serde_json::Value) -> Outcome<ClientJson> {
        self.signed(self.api.post("/api/clients"))
            .json(&body)
            .send()
            .await
    }

    pub async fn update(
        &self,
        id: impl Display,
        version: i64,
        body: serde_json::Value,
    ) -> Outcome<ClientJson> {
        self.signed(self.api.put(format!("/api/clients/{id}")))
            .if_match(version)
            .json(&body)
            .send()
            .await
    }

    /// Updates only the name, sending the rest as stored now.
    pub async fn rename(&self, id: impl Display, version: i64, name: &str) -> Outcome<ClientJson> {
        let id = id.to_string();
        let mut body = self.current(&id).await;
        body["name"] = json!(name);
        self.update(id, version, body).await
    }

    pub async fn rename_without_precondition(
        &self,
        id: impl Display,
        name: &str,
    ) -> Outcome<ClientJson> {
        let id = id.to_string();
        let mut body = self.current(&id).await;
        body["name"] = json!(name);
        self.signed(self.api.put(format!("/api/clients/{id}")))
            .json(&body)
            .send()
            .await
    }

    async fn current(&self, id: &str) -> serde_json::Value {
        match self.get(id).await {
            Ok(found) => found.0,
            Err(_) => json!({ "name": "", "feeBasisPoints": 0 }),
        }
    }
}

/// Every test's database starts as a copy of this: migrated and seeded.
pub const TEMPLATE: Template = Template::new("clients", |pool| {
    Box::pin(async move {
        app_db::run_migrations(&pool, &[clients::migrations()])
            .await
            .expect("migrate clients");
        seed::standard(&pool).await.expect("seed clients");
        // As in an environment seeded before this build: its subscriptions
        // receive none of the seeds' events, but an `earliest` one's backfill does.
        app_db::Worker::new(
            pool.clone(),
            Arc::new(app_domain::SystemClock),
            Default::default(),
        )
        .relay()
        .await
        .expect("relay the seeds' events");
    })
});

/// Tested directly: the directory has no HTTP entry point.
pub async fn seeded_directory(pool: PgPool) -> Arc<dyn clients_api::ClientDirectory> {
    clients::directory(&Context::new(pool, Arc::new(app_domain::SystemClock)))
}

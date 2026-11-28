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
use pipeline::{Application, PipelineEndpoints, seed};
use pipeline_api::events::v1;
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
    /// The search copy hasn't caught up with what pipeline had published yet.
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

json_newtype!(pub ApplicationJson);

impl From<Application> for ApplicationJson {
    /// Version `1`: seeded and freshly-created pipeline are always at it.
    fn from(w: Application) -> Self {
        Self(json!({
            "id": w.id().to_string(),
            "name": w.name(),
            "createdAt": w.created_at().to_rfc3339(),
            "version": "1",
        }))
    }
}

/// What a pipeline event carries about `application`.
pub fn announced(application: &Application) -> EventPayload<v1::Application, NoContext> {
    EventPayload::new(v1::Application {
        id: application.id().as_uuid(),
        name: application.name().to_string(),
    })
}

pub type PipelinePage = Page<ApplicationJson>;

json_newtype!(pub ApplicationMatchJson);

impl From<Application> for ApplicationMatchJson {
    fn from(w: Application) -> Self {
        Self(json!({ "id": w.id().to_string(), "name": w.name() }))
    }
}

pub type MatchesPage = Page<ApplicationMatchJson>;

/// The role every signed-in user has (ADR 0040), which pipeline' default grants name.
pub const USER: &str = "user";

pub struct Pipeline {
    api: TestApi,
    ctx: Context,
    worker: Worker,
    seeded_through: i64,
    verifier: JwtVerifier,
    /// The token later requests present, if any.
    caller: Mutex<Option<String>>,
}

impl Pipeline {
    pub async fn seeded(pool: PgPool) -> Self {
        // Fixed after the seeds, so what a test creates is the newest.
        let clock = Arc::new(FixedClock::new(seed_time(24 * 60)));
        let policies = pipeline::policies()
            .build()
            .expect("pipeline' policies load");
        let authorizer =
            Authorizer::from_policies(&[policies]).expect("pipeline' policies compile");
        let ctx = Context::new(pool, clock.clone()).with_authorizer(Arc::new(authorizer));
        let verifier = JwtVerifier::new("test-secret");
        let api = TestApi::new(PipelineEndpoints, ctx.idempotency(), |app| {
            app.accept(pipeline::provider(&ctx))
                .data(verifier.clone())
                .data(ctx.authorizer())
        });
        // Registered after the seeds, so the search copy starts from the backfill.
        let handlers = pipeline::handlers(&ctx);
        app_db::register_subscriptions(&ctx.pool(), clock.as_ref(), &handlers)
            .await
            .expect("register the search copy's subscription");
        let worker = ctx.worker(handlers);
        let seeded_through = worker.outbox_end().await.expect("read the outbox");
        let pipeline = Self {
            api,
            ctx,
            worker,
            seeded_through,
            verifier,
            caller: Mutex::new(None),
        };
        pipeline.sign_in_with_roles(&[USER]);
        pipeline
    }

    /// The rule set the endpoints are served under.
    pub fn authorizer(&self) -> Arc<Authorizer> {
        self.ctx.authorizer()
    }

    /// The ids of the stored pipeline `rows` holds, queried as the repository's
    /// list scopes it, through `C`'s columns.
    pub async fn ids_where<C: Columns>(&self, rows: Rows) -> Vec<uuid::Uuid> {
        let mut sql = QueryBuilder::new("SELECT id FROM pipeline.application");
        app_db::push_scope::<C>(&mut sql, Clause::Where, &rows);
        sql.build_query_scalar()
            .fetch_all(&self.ctx.pool())
            .await
            .expect("query the pipeline")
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

    /// Every `E` pipeline has announced to other modules, oldest first, with the
    /// version of the application each announces.
    pub async fn announced<E: Event>(&self) -> Vec<(Version, PayloadOf<E>)> {
        self.worker
            .published_after::<E>(self.seeded_through)
            .await
            .expect("read the outbox")
            .into_iter()
            .map(|event| (Version::from_i64(event.entity_version), event.data))
            .collect()
    }

    /// Delivers what pipeline has published to its search copy.
    pub async fn run_pending_events(&self) {
        self.worker
            .run_until_idle()
            .await
            .expect("the worker reaches the database");
    }

    pub async fn search(&self, name: &str) -> Outcome<MatchesPage> {
        self.signed(self.api.get("/api/pipeline/search"))
            .queries(&[("name", name.to_string())])
            .send()
            .await
    }

    pub async fn get(&self, id: impl Display) -> Outcome<ApplicationJson> {
        self.signed(self.api.get(format!("/api/pipeline/{id}")))
            .send()
            .await
    }

    pub async fn list(&self) -> PipelinePage {
        self.list_with(&[])
            .await
            .expect("listing pipeline never fails")
    }

    /// `sort` keys as the API names them, `-` prefix for descending.
    pub async fn list_sorted(&self, sort: &[&str]) -> Outcome<PipelinePage> {
        let query: Vec<_> = sort.iter().map(|key| ("sort", key.to_string())).collect();
        self.list_with(&query).await
    }

    async fn list_with(&self, query: &[(&str, String)]) -> Outcome<PipelinePage> {
        self.signed(self.api.get("/api/pipeline").queries(query))
            .send()
            .await
    }

    pub async fn create(&self, name: &str) -> Outcome<ApplicationJson> {
        self.signed(self.api.post("/api/pipeline"))
            .json(&json!({ "name": name }))
            .send()
            .await
    }

    pub async fn rename(
        &self,
        id: impl Display,
        version: i64,
        name: &str,
    ) -> Outcome<ApplicationJson> {
        self.signed(self.api.patch(format!("/api/pipeline/{id}")))
            .if_match(version)
            .json(&json!({ "name": name }))
            .send()
            .await
    }

    pub async fn rename_without_precondition(
        &self,
        id: impl Display,
        name: &str,
    ) -> Outcome<ApplicationJson> {
        self.signed(self.api.patch(format!("/api/pipeline/{id}")))
            .json(&json!({ "name": name }))
            .send()
            .await
    }
}

/// Every test's database starts as a copy of this: migrated and seeded.
pub const TEMPLATE: Template = Template::new("pipeline", |pool| {
    Box::pin(async move {
        app_db::run_migrations(&pool, &[pipeline::migrations()])
            .await
            .expect("migrate pipeline");
        seed::standard(&pool).await.expect("seed pipeline");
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

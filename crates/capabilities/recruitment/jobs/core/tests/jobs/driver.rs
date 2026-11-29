//! The only place in these tests that knows the transport (ADR 0004).

use app_authz::{Authorizer, Rows};
use app_db::{Clause, Columns, Worker};
use app_domain::{FixedClock, seed_time};
use app_events::{Event, PayloadOf};
use app_module::Context;
use app_persistence::Version;
use app_persistence::{EventPublisher, PendingEvent, Transactions};
use app_test_db::Template;
use app_web::testing::{Call, Page, Refused, TestApi};
use app_web::{Accept, JwtVerifier, json_newtype};
use clients_api::events::v1::{self as clients_events, ClientTopic};
use jobs::{Job, JobsEndpoints, seed};
use poem::EndpointExt;
use serde_json::{Value, json};
use sqlx::{PgPool, QueryBuilder};
use std::fmt::Display;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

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
    /// The copy of clients hasn't caught up with what clients had published yet.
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

json_newtype!(pub JobJson);

/// `job` as the API answers it at version `1`, with its client's name as the
/// copy of clients knows it.
pub fn job_json(job: &Job, client_name: Option<&str>) -> JobJson {
    JobJson(json!({
        "id": job.id().to_string(),
        "clientId": job.client_id().to_string(),
        "clientName": client_name,
        "title": job.title(),
        "description": job.description(),
        "requiredSkills": job.required_skills(),
        "salaryMin": job.salary_min(),
        "salaryMax": job.salary_max(),
        "location": job.location(),
        "workplace": job.workplace().as_str(),
        "status": job.status().as_str(),
        "createdAt": job.created_at().to_rfc3339(),
        "version": "1",
    }))
}

/// A request body for a job of `client` titled `title`, the rest defaulted.
pub fn job_request(client: Uuid, title: &str) -> Value {
    json!({
        "clientId": client.to_string(),
        "title": title,
        "requiredSkills": ["Go", " go ", "Kubernetes"],
        "salaryMin": 70000,
        "salaryMax": 90000,
        "location": "Berlin",
    })
}

pub type JobsPage = Page<JobJson>;

/// The names `clients` announced for its seeded clients, as the template publishes them.
pub const CLIENT_NAME_FIRST: &str = "Acme Fintech";
pub const CLIENT_NAME_SECOND: &str = "Globex";

/// Publishes a `clients` event naming `id`, as `clients` would.
async fn publish_client(ctx_pool: &PgPool, id: Uuid, name: &str, version: Version) {
    let clock = app_domain::SystemClock;
    let publisher = app_db::PgEventPublisher::new(Arc::new(clock));
    let mut tx = app_db::PgTransactions::new(ctx_pool.clone())
        .begin()
        .await
        .expect("begin");
    let event = if version == Version::FIRST {
        clients_events::ClientEvent::Created
    } else {
        clients_events::ClientEvent::Updated
    };
    publisher
        .publish(
            &mut tx,
            PendingEvent::on::<ClientTopic>(
                version,
                &clients_events::Client {
                    id,
                    name: name.into(),
                    industry: None,
                    fee_basis_points: 2000,
                    status: "active".into(),
                    owner: None,
                    contacts: vec![],
                },
                event,
            ),
        )
        .await
        .expect("publish");
    tx.commit().await.expect("commit");
}

/// The role every signed-in user has (ADR 0040), which jobs' default grants name.
pub const USER: &str = "user";

pub struct Jobs {
    api: TestApi,
    ctx: Context,
    worker: Worker,
    seeded_through: i64,
    verifier: JwtVerifier,
    /// The token later requests present, if any.
    caller: Mutex<Option<String>>,
}

impl Jobs {
    pub async fn seeded(pool: PgPool) -> Self {
        // Fixed after the seeds, so what a test creates is the newest.
        let clock = Arc::new(FixedClock::new(seed_time(24 * 60)));
        let policies = jobs::policies().build().expect("jobs' policies load");
        let authorizer = Authorizer::from_policies(&[policies]).expect("jobs' policies compile");
        let ctx = Context::new(pool, clock.clone()).with_authorizer(Arc::new(authorizer));
        let verifier = JwtVerifier::new("test-secret");
        let api = TestApi::new(JobsEndpoints, ctx.idempotency(), |app| {
            app.accept(jobs::provider(&ctx))
                .data(verifier.clone())
                .data(ctx.authorizer())
        });
        // Registered after the seeds, so the copy of clients starts from the backfill.
        let handlers = jobs::handlers(&ctx);
        app_db::register_subscriptions(&ctx.pool(), clock.as_ref(), &handlers)
            .await
            .expect("register the copy of clients' subscription");
        let worker = ctx.worker(handlers);
        let seeded_through = worker.outbox_end().await.expect("read the outbox");
        let jobs = Self {
            api,
            ctx,
            worker,
            seeded_through,
            verifier,
            caller: Mutex::new(None),
        };
        jobs.sign_in_with_roles(&[USER]);
        jobs
    }

    /// The rule set the endpoints are served under.
    pub fn authorizer(&self) -> Arc<Authorizer> {
        self.ctx.authorizer()
    }

    /// The ids of the stored jobs `rows` holds, queried as the repository's
    /// list scopes it, through `C`'s columns.
    pub async fn ids_where<C: Columns>(&self, rows: Rows) -> Vec<Uuid> {
        let mut sql = QueryBuilder::new("SELECT j.id FROM jobs.job j");
        app_db::push_scope::<C>(&mut sql, Clause::Where, &rows);
        sql.build_query_scalar()
            .fetch_all(&self.ctx.pool())
            .await
            .expect("query the jobs")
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

    /// Every `E` jobs has announced to other modules, oldest first, with the
    /// version of the job each announces.
    pub async fn announced<E: Event>(&self) -> Vec<(Version, PayloadOf<E>)> {
        self.worker
            .published_after::<E>(self.seeded_through)
            .await
            .expect("read the outbox")
            .into_iter()
            .map(|event| (Version::from_i64(event.entity_version), event.data))
            .collect()
    }

    /// Delivers what clients has published to the copy of clients.
    pub async fn run_pending_events(&self) {
        self.worker
            .run_until_idle()
            .await
            .expect("the worker reaches the database");
    }

    pub async fn get(&self, id: impl Display) -> Outcome<JobJson> {
        self.signed(self.api.get(format!("/api/jobs/{id}")))
            .send()
            .await
    }

    pub async fn list(&self) -> JobsPage {
        self.list_with(&[]).await.expect("listing jobs never fails")
    }

    /// `sort` keys as the API names them, `-` prefix for descending.
    pub async fn list_sorted(&self, sort: &[&str]) -> Outcome<JobsPage> {
        let query: Vec<_> = sort.iter().map(|key| ("sort", key.to_string())).collect();
        self.list_with(&query).await
    }

    async fn list_with(&self, query: &[(&str, String)]) -> Outcome<JobsPage> {
        self.signed(self.api.get("/api/jobs").queries(query))
            .send()
            .await
    }

    /// Narrowed by `query`: `clientId`, `status`, `skill`, `sort`, `limit`.
    pub async fn list_where(&self, query: &[(&str, &str)]) -> Outcome<JobsPage> {
        let query: Vec<_> = query.iter().map(|(k, v)| (*k, v.to_string())).collect();
        self.list_with(&query).await
    }

    pub async fn open(&self, body: Value) -> Outcome<JobJson> {
        self.signed(self.api.post("/api/jobs"))
            .json(&body)
            .send()
            .await
    }

    pub async fn update(&self, id: impl Display, version: i64, body: Value) -> Outcome<JobJson> {
        self.signed(self.api.put(format!("/api/jobs/{id}")))
            .if_match(version)
            .json(&body)
            .send()
            .await
    }

    pub async fn update_without_precondition(
        &self,
        id: impl Display,
        body: Value,
    ) -> Outcome<JobJson> {
        self.signed(self.api.put(format!("/api/jobs/{id}")))
            .json(&body)
            .send()
            .await
    }

    /// `clients` renames `id`, at `version`, as its event announces.
    pub async fn client_renamed(&self, id: Uuid, name: &str, version: Version) {
        publish_client(&self.ctx.pool(), id, name, version).await;
    }
}

/// Every test's database starts as a copy of this: migrated and seeded.
pub const TEMPLATE: Template = Template::new("jobs", |pool| {
    Box::pin(async move {
        app_db::run_migrations(&pool, &[jobs::migrations()])
            .await
            .expect("migrate jobs");
        seed::standard(&pool).await.expect("seed jobs");
        publish_client(
            &pool,
            seed::CLIENT_ID_FIRST,
            CLIENT_NAME_FIRST,
            Version::FIRST,
        )
        .await;
        publish_client(
            &pool,
            seed::CLIENT_ID_SECOND,
            CLIENT_NAME_SECOND,
            Version::FIRST,
        )
        .await;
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
pub async fn seeded_directory(pool: PgPool) -> Arc<dyn jobs_api::JobDirectory> {
    jobs::directory(&Context::new(pool, Arc::new(app_domain::SystemClock)))
}

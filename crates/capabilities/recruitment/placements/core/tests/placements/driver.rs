//! The only place in these tests that knows the transport (ADR 0004). The
//! providers (candidates, jobs, clients, pipeline) are stubbed as a
//! subscriber's driver does: it publishes their events itself.

use app_authz::{Authorizer, Rows};
use app_db::{Clause, Columns, Worker};
use app_domain::{FixedClock, seed_time, well_known_id};
use app_error::AppResult;
use app_events::{Event, PayloadOf};
use app_module::Context;
use app_persistence::{Handlers, PendingEvent, Version};
use app_test_db::Template;
use app_web::testing::{Call, Page, Refused, TestApi};
use app_web::{Accept, JwtVerifier, json_newtype};
use async_trait::async_trait;
use candidates_api::CandidateDirectory;
use candidates_api::events::v1 as candidates;
use clients_api::ClientDirectory;
use clients_api::events::v1 as clients;
use jobs_api::JobDirectory;
use jobs_api::events::v1 as jobs;
use pipeline_api::events::v1 as pipeline;
use placements::{PlacementsEndpoints, seed};
use poem::EndpointExt;
use serde_json::{Value, json};
use sqlx::{PgPool, QueryBuilder};
use std::collections::HashMap;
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
    /// The copies haven't caught up with what the providers had published yet.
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

json_newtype!(pub PlacementJson);
json_newtype!(pub RevenueJson);

pub type PlacementsPage = Page<PlacementJson>;

/// The role every signed-in user has (ADR 0040), which placements' default grants name.
pub const USER: &str = "user";

/// What the providers have published before a test starts: the seeded
/// candidate, job and client the seeded placement names, and a second client
/// (fee 1500) with a second job.
pub const CANDIDATE: Uuid = seed::CANDIDATE_ID;
pub const OTHER_CANDIDATE: Uuid = well_known_id(4, 1, 1);
pub const JOB: Uuid = seed::JOB_ID;
pub const OTHER_JOB: Uuid = well_known_id(5, 1, 2);
pub const CLIENT: Uuid = seed::CLIENT_ID;
pub const OTHER_CLIENT: Uuid = well_known_id(3, 1, 2);

pub fn candidate(id: Uuid, name: &str) -> candidates::Candidate {
    candidates::Candidate {
        id,
        name: name.into(),
        email: None,
        skills: Vec::new(),
        seniority: "senior".into(),
        location: String::new(),
        remote_preference: "remote".into(),
        salary_expectation: None,
        status: "active".into(),
    }
}

pub fn job(id: Uuid, client_id: Uuid, title: &str) -> jobs::Job {
    jobs::Job {
        id,
        client_id,
        title: title.into(),
        required_skills: Vec::new(),
        salary_min: None,
        salary_max: None,
        location: String::new(),
        workplace: "remote".into(),
        status: "open".into(),
    }
}

pub fn client(id: Uuid, name: &str, fee_basis_points: u32) -> clients::Client {
    clients::Client {
        id,
        name: name.into(),
        industry: None,
        fee_basis_points,
        status: "active".into(),
        owner: None,
        contacts: Vec::new(),
    }
}

/// An application as the pipeline announces it moving to `stage`.
pub fn application(
    id: Uuid,
    candidate_id: Uuid,
    job_id: Uuid,
    stage: &str,
    salary: Option<i64>,
) -> pipeline::Application {
    pipeline::Application {
        id,
        candidate_id,
        job_id,
        stage: stage.into(),
        previous_stage: Some("offer".into()),
        salary,
    }
}

/// Stands in for the candidates, jobs and clients modules, which these tests
/// don't run: knows what the driver has published of each.
#[derive(Default)]
struct Providers {
    candidates: Mutex<HashMap<Uuid, candidates::Candidate>>,
    jobs: Mutex<HashMap<Uuid, jobs::Job>>,
    clients: Mutex<HashMap<Uuid, clients::Client>>,
}

#[async_trait]
impl CandidateDirectory for Providers {
    async fn exists(&self, id: Uuid) -> AppResult<bool> {
        Ok(self.candidates.lock().unwrap().contains_key(&id))
    }

    async fn names(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        let candidates = self.candidates.lock().unwrap();
        Ok(ids
            .iter()
            .filter_map(|id| candidates.get(id).map(|c| (*id, c.name.clone())))
            .collect())
    }
}

#[async_trait]
impl JobDirectory for Providers {
    async fn client_of(&self, id: Uuid) -> AppResult<Option<Uuid>> {
        Ok(self.jobs.lock().unwrap().get(&id).map(|j| j.client_id))
    }

    async fn titles(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        let jobs = self.jobs.lock().unwrap();
        Ok(ids
            .iter()
            .filter_map(|id| jobs.get(id).map(|j| (*id, j.title.clone())))
            .collect())
    }
}

#[async_trait]
impl ClientDirectory for Providers {
    async fn fee_basis_points(&self, id: Uuid) -> AppResult<Option<u32>> {
        Ok(self
            .clients
            .lock()
            .unwrap()
            .get(&id)
            .map(|c| c.fee_basis_points))
    }

    async fn names(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        let clients = self.clients.lock().unwrap();
        Ok(ids
            .iter()
            .filter_map(|id| clients.get(id).map(|c| (*id, c.name.clone())))
            .collect())
    }
}

fn handlers(ctx: &Context, providers: &Arc<Providers>) -> Handlers {
    placements::handlers(ctx, providers.clone(), providers.clone(), providers.clone())
}

pub struct Placements {
    api: TestApi,
    ctx: Context,
    worker: Worker,
    seeded_through: i64,
    verifier: JwtVerifier,
    /// The token later requests present, if any.
    caller: Mutex<Option<String>>,
    providers: Arc<Providers>,
    /// The version each provider key was last published at.
    versions: Mutex<std::collections::HashMap<String, i64>>,
}

impl Placements {
    /// Added to an app whose providers had already published their seeds, so
    /// its copies start from their backfill; caught up.
    pub async fn seeded(pool: PgPool) -> Self {
        let placements = Self::added_after_the_seeds(pool).await;
        placements.run_pending_events().await;
        placements
    }

    /// As [`seeded`](Self::seeded), before its worker has run: its copies
    /// haven't caught up.
    pub async fn added_after_the_seeds(pool: PgPool) -> Self {
        // Fixed after the seeds, so what a test makes is the newest.
        let clock = Arc::new(FixedClock::new(seed_time(24 * 60)));
        let policies = placements::policies()
            .build()
            .expect("placements' policies load");
        let authorizer =
            Authorizer::from_policies(&[policies]).expect("placements' policies compile");
        let ctx = Context::new(pool, clock.clone()).with_authorizer(Arc::new(authorizer));
        let verifier = JwtVerifier::new("test-secret");
        let providers = Arc::new(Providers::default());
        let api = TestApi::new(PlacementsEndpoints, ctx.idempotency(), |app| {
            app.accept(placements::provider(
                &ctx,
                providers.clone(),
                providers.clone(),
                providers.clone(),
            ))
            .data(verifier.clone())
            .data(ctx.authorizer())
        });
        let worker = ctx.worker(handlers(&ctx, &providers));
        let placements = Self {
            api,
            worker,
            seeded_through: 0,
            verifier,
            caller: Mutex::new(None),
            providers,
            versions: Mutex::new(Default::default()),
            ctx,
        };
        placements
            .candidate_published(candidate(CANDIDATE, "Grace Hopper"))
            .await;
        placements
            .candidate_published(candidate(OTHER_CANDIDATE, "Ada Lovelace"))
            .await;
        placements
            .client_published(client(CLIENT, "Acme", 2000))
            .await;
        placements
            .client_published(client(OTHER_CLIENT, "Globex", 1500))
            .await;
        placements
            .job_published(job(JOB, CLIENT, "Senior Rust Engineer"))
            .await;
        placements
            .job_published(job(OTHER_JOB, OTHER_CLIENT, "Frontend Developer"))
            .await;
        placements
            .ctx
            .worker(Handlers::new())
            .relay()
            .await
            .expect("relay the providers' events");
        app_db::register_subscriptions(
            &placements.ctx.pool(),
            placements.ctx.clock().as_ref(),
            &handlers(&placements.ctx, &placements.providers),
        )
        .await
        .expect("register placements' subscriptions");
        let seeded_through = placements
            .worker
            .outbox_end()
            .await
            .expect("read the outbox");
        let placements = Self {
            seeded_through,
            ..placements
        };
        placements.sign_in_with_roles(&[USER]);
        placements
    }

    /// The rule set the endpoints are served under.
    pub fn authorizer(&self) -> Arc<Authorizer> {
        self.ctx.authorizer()
    }

    /// The ids of the stored placements `rows` holds, queried as the repository's
    /// list scopes it, through `C`'s columns.
    pub async fn ids_where<C: Columns>(&self, rows: Rows) -> Vec<Uuid> {
        let mut sql = QueryBuilder::new("SELECT p.id FROM placements.placement p");
        app_db::push_scope::<C>(&mut sql, Clause::Where, &rows);
        sql.build_query_scalar()
            .fetch_all(&self.ctx.pool())
            .await
            .expect("query the placements")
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

    /// Every `E` placements has announced to other modules, oldest first, with the
    /// version of the placement each announces.
    pub async fn announced<E: Event>(&self) -> Vec<(Version, PayloadOf<E>)> {
        self.worker
            .published_after::<E>(self.seeded_through)
            .await
            .expect("read the outbox")
            .into_iter()
            .map(|event| (Version::from_i64(event.entity_version), event.data))
            .collect()
    }

    /// Delivers what has been published, as the worker would.
    pub async fn run_pending_events(&self) {
        self.worker
            .run_until_idle()
            .await
            .expect("the worker reaches the database");
    }

    fn next_version(&self, key: String) -> Version {
        let mut versions = self.versions.lock().unwrap();
        let version = versions.entry(key).or_insert(0);
        *version += 1;
        Version::from_i64(*version)
    }

    async fn publish(&self, event: PendingEvent) {
        let mut tx = self.ctx.transactions().begin().await.expect("begin");
        self.ctx
            .publisher()
            .publish(&mut tx, event)
            .await
            .expect("publish");
        tx.commit().await.expect("commit");
    }

    pub async fn candidate_published(&self, candidate: candidates::Candidate) {
        self.providers
            .candidates
            .lock()
            .unwrap()
            .insert(candidate.id, candidate.clone());
        let version = self.next_version(format!("c{}", candidate.id));
        self.publish(PendingEvent::on::<candidates::CandidateTopic>(
            version,
            &candidate,
            candidates::CandidateEvent::Registered,
        ))
        .await;
    }

    pub async fn job_published(&self, job: jobs::Job) {
        self.providers
            .jobs
            .lock()
            .unwrap()
            .insert(job.id, job.clone());
        let version = self.next_version(format!("j{}", job.id));
        self.publish(PendingEvent::on::<jobs::JobTopic>(
            version,
            &job,
            jobs::JobEvent::Opened,
        ))
        .await;
    }

    pub async fn client_published(&self, client: clients::Client) {
        self.providers
            .clients
            .lock()
            .unwrap()
            .insert(client.id, client.clone());
        let version = self.next_version(format!("cl{}", client.id));
        self.publish(PendingEvent::on::<clients::ClientTopic>(
            version,
            &client,
            clients::ClientEvent::Updated,
        ))
        .await;
    }

    /// The pipeline announces the application moving to its stage; not yet delivered.
    pub async fn stage_changed(&self, application: pipeline::Application) {
        let version = self.next_version(format!("a{}", application.id));
        self.publish(PendingEvent::on::<pipeline::ApplicationTopic>(
            version,
            &application,
            pipeline::ApplicationEvent::StageChanged,
        ))
        .await;
    }

    /// The pipeline places a new application of `CANDIDATE` for `job` at
    /// `salary`, and the worker delivers it. Returns the application's id.
    pub async fn placed(&self, job: Uuid, salary: i64) -> Uuid {
        let id = Uuid::new_v4();
        self.stage_changed(application(id, CANDIDATE, job, "placed", Some(salary)))
            .await;
        self.run_pending_events().await;
        id
    }

    pub async fn get(&self, id: impl Display) -> Outcome<PlacementJson> {
        self.signed(self.api.get(format!("/api/placements/{id}")))
            .send()
            .await
    }

    pub async fn list(&self) -> PlacementsPage {
        self.list_with(&[])
            .await
            .expect("listing placements never fails")
    }

    pub async fn list_with(&self, query: &[(&str, String)]) -> Outcome<PlacementsPage> {
        self.signed(self.api.get("/api/placements").queries(query))
            .send()
            .await
    }

    /// The placement made from `application`, as listed.
    pub async fn of_application(&self, application: Uuid) -> Option<PlacementJson> {
        let page = self.list_with(&[]).await.expect("listing never fails");
        page.items
            .into_iter()
            .find(|p| p["applicationId"] == json!(application.to_string()))
    }

    pub async fn update(
        &self,
        id: impl Display,
        version: i64,
        body: Value,
    ) -> Outcome<PlacementJson> {
        self.signed(self.api.put(format!("/api/placements/{id}")))
            .if_match(version)
            .json(&body)
            .send()
            .await
    }

    pub async fn update_without_precondition(
        &self,
        id: impl Display,
        body: Value,
    ) -> Outcome<PlacementJson> {
        self.signed(self.api.put(format!("/api/placements/{id}")))
            .json(&body)
            .send()
            .await
    }

    pub async fn revenue(&self, query: &[(&str, String)]) -> Outcome<RevenueJson> {
        self.signed(self.api.get("/api/placements/revenue").queries(query))
            .send()
            .await
    }
}

/// Every test's database starts as a copy of this: migrated and seeded.
pub const TEMPLATE: Template = Template::new("placements", |pool| {
    Box::pin(async move {
        app_db::run_migrations(&pool, &[placements::migrations()])
            .await
            .expect("migrate placements");
        seed::standard(&pool).await.expect("seed placements");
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

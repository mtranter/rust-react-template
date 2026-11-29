//! The only place in these tests that knows the transport (ADR 0004).

use app_authz::{Authorizer, Rows};
use app_db::{Clause, Columns, Worker};
use app_domain::{FixedClock, seed_time};
use app_error::AppResult;
use app_events::{Event, PayloadOf};
use app_module::Context;
use app_persistence::{EventPublisher, PendingEvent, Transactions, Version};
use app_test_db::Template;
use app_web::testing::{Call, Page, Refused, TestApi};
use app_web::{Accept, JwtVerifier, json_newtype};
use async_trait::async_trait;
use candidates_api::CandidateDirectory;
use candidates_api::events::v1::{self as candidates_events, CandidateTopic};
use jobs_api::JobDirectory;
use jobs_api::events::v1::{self as jobs_events, JobTopic};
use pipeline::{Application, PipelineEndpoints, seed};
use pipeline_api::events::v1;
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
    Conflict,
    PreconditionRequired,
    Stale,
    /// The copies of candidates and jobs haven't caught up yet.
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
            "conflict" => Refusal::Conflict,
            "precondition_required" => Refusal::PreconditionRequired,
            "precondition_failed" => Refusal::Stale,
            "unavailable" => Refusal::Unavailable,
            other => panic!("unexpected error code {other}"),
        }
    }
}

pub type Outcome<T> = Result<T, Refusal>;

json_newtype!(pub ApplicationJson);

pub type ApplicationsPage = Page<ApplicationJson>;

/// The names `candidates` and `jobs` announced for the ids the seed uses.
pub const CANDIDATE_NAME_FIRST: &str = "Ada Lovelace";
pub const CANDIDATE_NAME_SECOND: &str = "Grace Hopper";
pub const JOB_TITLE_FIRST: &str = "Senior Rust Engineer";
pub const JOB_TITLE_SECOND: &str = "Frontend Developer";

/// `application` as the API answers it at version `1`, with the names the
/// copies hold.
pub fn application_json(
    a: &Application,
    candidate_name: Option<&str>,
    job_title: Option<&str>,
) -> ApplicationJson {
    ApplicationJson(json!({
        "id": a.id().to_string(),
        "candidateId": a.candidate_id().to_string(),
        "candidateName": candidate_name,
        "jobId": a.job_id().to_string(),
        "jobTitle": job_title,
        "stage": a.stage().as_str(),
        "salary": a.salary(),
        "createdAt": a.created_at().to_rfc3339(),
        "stageChangedAt": a.stage_changed_at().to_rfc3339(),
        "version": "1",
    }))
}

/// What a pipeline event carries about `a`.
pub fn announced(a: &Application, previous_stage: Option<&str>) -> v1::Application {
    v1::Application {
        id: a.id().as_uuid(),
        candidate_id: a.candidate_id(),
        job_id: a.job_id(),
        stage: a.stage().as_str().into(),
        previous_stage: previous_stage.map(Into::into),
        salary: a.salary(),
    }
}

async fn publish(pool: &PgPool, pending: PendingEvent) {
    let publisher = app_db::PgEventPublisher::new(Arc::new(app_domain::SystemClock));
    let mut tx = app_db::PgTransactions::new(pool.clone())
        .begin()
        .await
        .expect("begin");
    publisher.publish(&mut tx, pending).await.expect("publish");
    tx.commit().await.expect("commit");
}

/// Publishes a `candidates` event naming `id`, as `candidates` would.
async fn publish_candidate(pool: &PgPool, id: Uuid, name: &str, version: Version) {
    let event = if version == Version::FIRST {
        candidates_events::CandidateEvent::Registered
    } else {
        candidates_events::CandidateEvent::Updated
    };
    let candidate = candidates_events::Candidate {
        id,
        name: name.into(),
        email: None,
        skills: vec![],
        seniority: "senior".into(),
        location: "London".into(),
        remote_preference: "hybrid".into(),
        salary_expectation: None,
        status: "active".into(),
    };
    publish(
        pool,
        PendingEvent::on::<CandidateTopic>(version, &candidate, event),
    )
    .await;
}

/// Publishes a `jobs` event titling `id`, as `jobs` would.
async fn publish_job(pool: &PgPool, id: Uuid, title: &str, version: Version) {
    let event = if version == Version::FIRST {
        jobs_events::JobEvent::Opened
    } else {
        jobs_events::JobEvent::Updated
    };
    let job = jobs_events::Job {
        id,
        client_id: Uuid::nil(),
        title: title.into(),
        required_skills: vec![],
        salary_min: None,
        salary_max: None,
        location: String::new(),
        workplace: "remote".into(),
        status: "open".into(),
    };
    publish(pool, PendingEvent::on::<JobTopic>(version, &job, event)).await;
}

/// Stands in for the candidates module, which these tests don't run: knows the
/// seeded applications' candidates by the names [`publish_candidate`] gives
/// them, and as [`Pipeline::candidate_renamed`] renames them.
struct KnownCandidates(Mutex<HashMap<Uuid, String>>);

impl KnownCandidates {
    fn seeded() -> Self {
        Self(Mutex::new(HashMap::from([
            (seed::CANDIDATE_ID_FIRST, CANDIDATE_NAME_FIRST.to_string()),
            (seed::CANDIDATE_ID_SECOND, CANDIDATE_NAME_SECOND.to_string()),
        ])))
    }
}

#[async_trait]
impl CandidateDirectory for KnownCandidates {
    async fn exists(&self, id: Uuid) -> AppResult<bool> {
        Ok(self.0.lock().unwrap().contains_key(&id))
    }

    async fn names(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        let known = self.0.lock().unwrap();
        Ok(ids
            .iter()
            .filter_map(|id| known.get(id).map(|name| (*id, name.clone())))
            .collect())
    }
}

/// Stands in for the jobs module: knows the seeded applications' jobs.
struct KnownJobs;

#[async_trait]
impl JobDirectory for KnownJobs {
    async fn client_of(&self, id: Uuid) -> AppResult<Option<Uuid>> {
        Ok(self.titles(&[id]).await?.contains_key(&id).then(Uuid::nil))
    }

    async fn titles(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        let known = [
            (seed::JOB_ID_FIRST, JOB_TITLE_FIRST),
            (seed::JOB_ID_SECOND, JOB_TITLE_SECOND),
        ];
        Ok(known
            .into_iter()
            .filter(|(id, _)| ids.contains(id))
            .map(|(id, title)| (id, title.to_string()))
            .collect())
    }
}

/// The role every signed-in user has (ADR 0040), which pipeline's default grants name.
pub const USER: &str = "user";

pub struct Pipeline {
    api: TestApi,
    ctx: Context,
    worker: Worker,
    seeded_through: i64,
    candidates: Arc<KnownCandidates>,
    verifier: JwtVerifier,
    /// The token later requests present, if any.
    caller: Mutex<Option<String>>,
}

impl Pipeline {
    /// Seeded, with the copies of candidates and jobs caught up.
    pub async fn seeded(pool: PgPool) -> Self {
        let pipeline = Self::seeded_behind(pool).await;
        pipeline.run_pending_events().await;
        pipeline
    }

    /// Seeded, with the copies not yet built.
    pub async fn seeded_behind(pool: PgPool) -> Self {
        // Fixed after the seeds, so what a test creates is the newest.
        let clock = Arc::new(FixedClock::new(seed_time(24 * 60)));
        let policies = pipeline::policies()
            .build()
            .expect("pipeline's policies load");
        let authorizer =
            Authorizer::from_policies(&[policies]).expect("pipeline's policies compile");
        let ctx = Context::new(pool, clock.clone()).with_authorizer(Arc::new(authorizer));
        let verifier = JwtVerifier::new("test-secret");
        let candidates = Arc::new(KnownCandidates::seeded());
        let api = TestApi::new(PipelineEndpoints, ctx.idempotency(), |app| {
            app.accept(pipeline::provider(
                &ctx,
                candidates.clone(),
                Arc::new(KnownJobs),
            ))
            .data(verifier.clone())
            .data(ctx.authorizer())
        });
        // Registered after the seeds, so the copies start from the backfill.
        let handlers = pipeline::handlers(&ctx);
        app_db::register_subscriptions(&ctx.pool(), clock.as_ref(), &handlers)
            .await
            .expect("register the copies' subscriptions");
        let worker = ctx.worker(handlers);
        let seeded_through = worker.outbox_end().await.expect("read the outbox");
        let pipeline = Self {
            api,
            ctx,
            worker,
            seeded_through,
            candidates,
            verifier,
            caller: Mutex::new(None),
        };
        pipeline.sign_in_with_roles(&[USER]);
        pipeline
    }

    pub fn authorizer(&self) -> Arc<Authorizer> {
        self.ctx.authorizer()
    }

    /// The ids of the stored applications `rows` holds, queried as the
    /// repository's list scopes it, through `C`'s columns.
    pub async fn ids_where<C: Columns>(&self, rows: Rows) -> Vec<Uuid> {
        let mut sql = QueryBuilder::new("SELECT a.id FROM pipeline.application a");
        app_db::push_scope::<C>(&mut sql, Clause::Where, &rows);
        sql.build_query_scalar()
            .fetch_all(&self.ctx.pool())
            .await
            .expect("query the applications")
    }

    /// Later requests present a real token of a user holding `user` and `roles`.
    pub fn sign_in_with_roles(&self, roles: &[&str]) {
        self.ctx.authorizer().assign_in_memory("a-user", roles);
        let token = self.verifier.issue("a-user", 60).expect("issue token");
        *self.caller.lock().unwrap() = Some(token);
    }

    pub fn sign_out(&self) {
        *self.caller.lock().unwrap() = None;
    }

    fn signed<'c>(&self, call: Call<'c>) -> Call<'c> {
        match self.caller.lock().unwrap().as_ref() {
            Some(token) => call.bearer(token),
            None => call,
        }
    }

    /// Every `E` pipeline has announced, oldest first, with its version.
    pub async fn announced<E: Event>(&self) -> Vec<(Version, PayloadOf<E>)> {
        self.worker
            .published_after::<E>(self.seeded_through)
            .await
            .expect("read the outbox")
            .into_iter()
            .map(|event| (Version::from_i64(event.entity_version), event.data))
            .collect()
    }

    /// Delivers what candidates and jobs have published to the copies.
    pub async fn run_pending_events(&self) {
        self.worker
            .run_until_idle()
            .await
            .expect("the worker reaches the database");
    }

    /// `candidates` renames `id`, at `version`.
    pub async fn candidate_renamed(&self, id: Uuid, name: &str, version: Version) {
        self.candidates.0.lock().unwrap().insert(id, name.into());
        publish_candidate(&self.ctx.pool(), id, name, version).await;
    }

    pub async fn get(&self, id: impl Display) -> Outcome<ApplicationJson> {
        self.signed(self.api.get(format!("/api/pipeline/applications/{id}")))
            .send()
            .await
    }

    pub async fn list(&self) -> ApplicationsPage {
        self.list_where(&[])
            .await
            .expect("listing applications never fails once caught up")
    }

    /// Narrowed by `query`: `jobId`, `candidateId`, `stage`, `sort`, `limit`.
    pub async fn list_where(&self, query: &[(&str, &str)]) -> Outcome<ApplicationsPage> {
        let query: Vec<_> = query.iter().map(|(k, v)| (*k, v.to_string())).collect();
        self.signed(self.api.get("/api/pipeline/applications").queries(&query))
            .send()
            .await
    }

    pub async fn create(&self, body: Value) -> Outcome<ApplicationJson> {
        self.signed(self.api.post("/api/pipeline/applications"))
            .json(&body)
            .send()
            .await
    }

    pub async fn move_to(
        &self,
        id: impl Display,
        version: i64,
        body: Value,
    ) -> Outcome<ApplicationJson> {
        self.signed(
            self.api
                .put(format!("/api/pipeline/applications/{id}/stage")),
        )
        .if_match(version)
        .json(&body)
        .send()
        .await
    }

    pub async fn move_without_precondition(
        &self,
        id: impl Display,
        body: Value,
    ) -> Outcome<ApplicationJson> {
        self.signed(
            self.api
                .put(format!("/api/pipeline/applications/{id}/stage")),
        )
        .json(&body)
        .send()
        .await
    }
}

/// Every test's database starts as a copy of this: migrated and seeded, with
/// the candidates and jobs the seed names announced.
pub const TEMPLATE: Template = Template::new("pipeline", |pool| {
    Box::pin(async move {
        app_db::run_migrations(&pool, &[pipeline::migrations()])
            .await
            .expect("migrate pipeline");
        seed::standard(&pool).await.expect("seed pipeline");
        let first = Version::FIRST;
        publish_candidate(&pool, seed::CANDIDATE_ID_FIRST, CANDIDATE_NAME_FIRST, first).await;
        publish_candidate(
            &pool,
            seed::CANDIDATE_ID_SECOND,
            CANDIDATE_NAME_SECOND,
            first,
        )
        .await;
        publish_job(&pool, seed::JOB_ID_FIRST, JOB_TITLE_FIRST, first).await;
        publish_job(&pool, seed::JOB_ID_SECOND, JOB_TITLE_SECOND, first).await;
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
pub async fn seeded_directory(pool: PgPool) -> Arc<dyn pipeline_api::ApplicationDirectory> {
    pipeline::directory(&Context::new(pool, Arc::new(app_domain::SystemClock)))
}

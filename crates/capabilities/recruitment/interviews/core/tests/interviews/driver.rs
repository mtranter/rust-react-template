//! The only place in these tests that knows the transport (ADR 0004).

use app_authz::{Authorizer, Rows};
use app_db::{Clause, Columns, Worker};
use app_domain::{FixedClock, seed_time};
use app_error::AppResult;
use app_events::{Event, PayloadOf};
use app_module::Context;
use app_persistence::Version;
use app_persistence::{EventPublisher, PendingEvent, Transactions};
use app_test_db::Template;
use app_web::testing::{Call, Page, Refused, TestApi};
use app_web::{Accept, JwtVerifier, json_newtype};
use async_trait::async_trait;
use candidates_api::CandidateDirectory;
use candidates_api::events::v1 as candidates;
use interviews::{Interview, InterviewsEndpoints, seed};
use jobs_api::JobDirectory;
use jobs_api::events::v1 as jobs;
use pipeline_api::events::v1 as pipeline;
use pipeline_api::{ApplicationDirectory, ApplicationRef};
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
    /// The copies haven't caught up with what their providers had published yet.
    Unavailable,
    /// The interview is no longer in a state that allows it.
    Conflict,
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
            "conflict" => Refusal::Conflict,
            other => panic!("unexpected error code {other}"),
        }
    }
}

pub type Outcome<T> = Result<T, Refusal>;

json_newtype!(pub InterviewJson);

/// The names the providers' events give the seeded applications' candidate and job.
pub const CANDIDATE_FIRST: Uuid = Uuid::from_u128(0xC1);
pub const CANDIDATE_SECOND: Uuid = Uuid::from_u128(0xC2);
pub const JOB: Uuid = Uuid::from_u128(0x10B);
pub const CANDIDATE_NAME_FIRST: &str = "Ada Lovelace";
pub const CANDIDATE_NAME_SECOND: &str = "Brian Kernighan";
pub const JOB_TITLE: &str = "Staff Engineer";

/// `interview` as the API answers it at version `version`, its application
/// being one of the seeded ones.
pub fn interview_json(interview: &Interview, version: i64) -> InterviewJson {
    let (candidate, name) = if interview.application_id() == seed::APPLICATION_FIRST {
        (CANDIDATE_FIRST, CANDIDATE_NAME_FIRST)
    } else {
        (CANDIDATE_SECOND, CANDIDATE_NAME_SECOND)
    };
    let slot = interview.slot();
    InterviewJson(json!({
        "id": interview.id().to_string(),
        "applicationId": interview.application_id().to_string(),
        "candidateId": candidate.to_string(),
        "jobId": JOB.to_string(),
        "candidateName": name,
        "jobTitle": JOB_TITLE,
        "kind": slot.kind.as_str(),
        "scheduledAt": slot.scheduled_at.to_rfc3339(),
        "durationMinutes": slot.duration_minutes,
        "interviewers": slot.interviewers,
        "location": slot.location,
        "status": interview.status().as_str(),
        "outcome": interview.outcome().map(|o| o.as_str()),
        "feedback": interview.feedback(),
        "createdAt": interview.created_at().to_rfc3339(),
        "version": version.to_string(),
    }))
}

/// A slot request body, the rest defaulted.
pub fn slot(kind: &str, at: &str) -> Value {
    json!({
        "kind": kind,
        "scheduledAt": at,
        "durationMinutes": 60,
        "interviewers": [" Grace Hopper ", "Linus"],
        "location": "Room 4",
    })
}

pub fn schedule_request(application: Uuid, kind: &str, at: &str) -> Value {
    let mut body = slot(kind, at);
    body["applicationId"] = json!(application.to_string());
    body
}

pub type InterviewsPage = Page<InterviewJson>;

async fn publish(pool: &PgPool, event: PendingEvent) {
    let publisher = app_db::PgEventPublisher::new(Arc::new(app_domain::SystemClock));
    let mut tx = app_db::PgTransactions::new(pool.clone())
        .begin()
        .await
        .expect("begin");
    publisher.publish(&mut tx, event).await.expect("publish");
    tx.commit().await.expect("commit");
}

/// Publishes a `pipeline` event for application `id`, as `pipeline` would.
pub async fn publish_application(
    pool: &PgPool,
    id: Uuid,
    candidate: Uuid,
    stage: &str,
    version: Version,
) {
    let event = if version == Version::FIRST {
        pipeline::ApplicationEvent::Created
    } else {
        pipeline::ApplicationEvent::StageChanged
    };
    let application = pipeline::Application {
        id,
        candidate_id: candidate,
        job_id: JOB,
        stage: stage.into(),
        previous_stage: None,
        salary: None,
    };
    publish(
        pool,
        PendingEvent::on::<pipeline::ApplicationTopic>(version, &application, event),
    )
    .await;
}

async fn publish_providers(pool: &PgPool) {
    for (id, name) in [
        (CANDIDATE_FIRST, CANDIDATE_NAME_FIRST),
        (CANDIDATE_SECOND, CANDIDATE_NAME_SECOND),
    ] {
        let candidate = candidates::Candidate {
            id,
            name: name.into(),
            email: None,
            skills: vec![],
            seniority: "senior".into(),
            location: "London".into(),
            remote_preference: "remote".into(),
            salary_expectation: None,
            status: "active".into(),
        };
        publish(
            pool,
            PendingEvent::on::<candidates::CandidateTopic>(
                Version::FIRST,
                &candidate,
                candidates::CandidateEvent::Registered,
            ),
        )
        .await;
    }
    let job = jobs::Job {
        id: JOB,
        client_id: Uuid::from_u128(0xC11E),
        title: JOB_TITLE.into(),
        required_skills: vec![],
        salary_min: None,
        salary_max: None,
        location: String::new(),
        workplace: "remote".into(),
        status: "open".into(),
    };
    publish(
        pool,
        PendingEvent::on::<jobs::JobTopic>(Version::FIRST, &job, jobs::JobEvent::Opened),
    )
    .await;
    publish_application(
        pool,
        seed::APPLICATION_FIRST,
        CANDIDATE_FIRST,
        "interviewing",
        Version::FIRST,
    )
    .await;
    publish_application(
        pool,
        seed::APPLICATION_SECOND,
        CANDIDATE_SECOND,
        "screened",
        Version::FIRST,
    )
    .await;
}

/// Stands in for the pipeline module, which these tests don't run: knows the
/// seeded applications, at the stages [`publish_providers`] announces, and
/// what [`Interviews::application_moved`] moves them to.
#[derive(Default)]
struct KnownApplications(Mutex<HashMap<Uuid, ApplicationRef>>);

impl KnownApplications {
    fn seeded() -> Self {
        let known = Self::default();
        known.moved(seed::APPLICATION_FIRST, CANDIDATE_FIRST, "interviewing");
        known.moved(seed::APPLICATION_SECOND, CANDIDATE_SECOND, "screened");
        known
    }

    fn moved(&self, id: Uuid, candidate: Uuid, stage: &str) {
        self.0
            .lock()
            .unwrap()
            .insert(id, ApplicationRef::new(candidate, JOB, stage));
    }
}

#[async_trait]
impl ApplicationDirectory for KnownApplications {
    async fn application(&self, id: Uuid) -> AppResult<Option<ApplicationRef>> {
        Ok(self.0.lock().unwrap().get(&id).cloned())
    }
}

/// Stands in for the candidates and jobs modules: knows the names
/// [`publish_providers`] gives the seeded applications' candidates and job.
struct KnownNames;

#[async_trait]
impl CandidateDirectory for KnownNames {
    async fn exists(&self, id: Uuid) -> AppResult<bool> {
        Ok(self.names(&[id]).await?.contains_key(&id))
    }

    async fn names(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        Ok([
            (CANDIDATE_FIRST, CANDIDATE_NAME_FIRST),
            (CANDIDATE_SECOND, CANDIDATE_NAME_SECOND),
        ]
        .into_iter()
        .filter(|(id, _)| ids.contains(id))
        .map(|(id, name)| (id, name.to_string()))
        .collect())
    }
}

#[async_trait]
impl JobDirectory for KnownNames {
    async fn client_of(&self, id: Uuid) -> AppResult<Option<Uuid>> {
        Ok((id == JOB).then(|| Uuid::from_u128(0xC11E)))
    }

    async fn titles(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        Ok(ids
            .iter()
            .filter(|id| **id == JOB)
            .map(|id| (*id, JOB_TITLE.to_string()))
            .collect())
    }
}

/// The role every signed-in user has (ADR 0040), which interviews' default grants name.
pub const USER: &str = "user";

pub struct Interviews {
    api: TestApi,
    ctx: Context,
    worker: Worker,
    seeded_through: i64,
    applications: Arc<KnownApplications>,
    verifier: JwtVerifier,
    /// The token later requests present, if any.
    caller: Mutex<Option<String>>,
}

impl Interviews {
    pub async fn seeded(pool: PgPool) -> Self {
        // Fixed after the seeds, so what a test creates is the newest.
        let clock = Arc::new(FixedClock::new(seed_time(24 * 60)));
        let policies = interviews::policies()
            .build()
            .expect("interviews' policies load");
        let authorizer =
            Authorizer::from_policies(&[policies]).expect("interviews' policies compile");
        let ctx = Context::new(pool, clock.clone()).with_authorizer(Arc::new(authorizer));
        let verifier = JwtVerifier::new("test-secret");
        let applications = Arc::new(KnownApplications::seeded());
        let api = TestApi::new(InterviewsEndpoints, ctx.idempotency(), |app| {
            app.accept(interviews::provider(
                &ctx,
                interviews::Providers {
                    applications: applications.clone(),
                    candidates: Arc::new(KnownNames),
                    jobs: Arc::new(KnownNames),
                },
            ))
            .data(verifier.clone())
            .data(ctx.authorizer())
        });
        // Registered after the seeds, so the copies start from the backfill.
        let handlers = interviews::handlers(&ctx);
        app_db::register_subscriptions(&ctx.pool(), clock.as_ref(), &handlers)
            .await
            .expect("register the copies' subscriptions");
        let worker = ctx.worker(handlers);
        let seeded_through = worker.outbox_end().await.expect("read the outbox");
        let interviews = Self {
            api,
            ctx,
            worker,
            seeded_through,
            applications,
            verifier,
            caller: Mutex::new(None),
        };
        interviews.sign_in_with_roles(&[USER]);
        interviews
    }

    /// The rule set the endpoints are served under.
    pub fn authorizer(&self) -> Arc<Authorizer> {
        self.ctx.authorizer()
    }

    /// The ids of the stored interviews `rows` holds, queried as the repository's
    /// list scopes it, through `C`'s columns.
    pub async fn ids_where<C: Columns>(&self, rows: Rows) -> Vec<uuid::Uuid> {
        let mut sql = QueryBuilder::new("SELECT i.id FROM interviews.interview i");
        app_db::push_scope::<C>(&mut sql, Clause::Where, &rows);
        sql.build_query_scalar()
            .fetch_all(&self.ctx.pool())
            .await
            .expect("query the interviews")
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

    /// Every `E` interviews has announced to other modules, oldest first, with the
    /// version of the interview each announces.
    pub async fn announced<E: Event>(&self) -> Vec<(Version, PayloadOf<E>)> {
        self.worker
            .published_after::<E>(self.seeded_through)
            .await
            .expect("read the outbox")
            .into_iter()
            .map(|event| (Version::from_i64(event.entity_version), event.data))
            .collect()
    }

    /// Delivers what interviews has published to its search copy.
    pub async fn run_pending_events(&self) {
        self.worker
            .run_until_idle()
            .await
            .expect("the worker reaches the database");
    }

    pub async fn get(&self, id: impl Display) -> Outcome<InterviewJson> {
        self.signed(self.api.get(format!("/api/interviews/{id}")))
            .send()
            .await
    }

    pub async fn list(&self) -> InterviewsPage {
        self.list_where(&[])
            .await
            .expect("listing interviews never fails")
    }

    /// Narrowed by `query`: `applicationId`, `candidateId`, `jobId`, `status`,
    /// `from`, `to`, `sort`, `limit`.
    pub async fn list_where(&self, query: &[(&str, &str)]) -> Outcome<InterviewsPage> {
        let query: Vec<_> = query.iter().map(|(k, v)| (*k, v.to_string())).collect();
        self.signed(self.api.get("/api/interviews").queries(&query))
            .send()
            .await
    }

    pub async fn schedule(&self, body: Value) -> Outcome<InterviewJson> {
        self.signed(self.api.post("/api/interviews"))
            .json(&body)
            .send()
            .await
    }

    pub async fn reschedule(
        &self,
        id: impl Display,
        version: i64,
        body: Value,
    ) -> Outcome<InterviewJson> {
        self.signed(self.api.put(format!("/api/interviews/{id}/slot")))
            .if_match(version)
            .json(&body)
            .send()
            .await
    }

    pub async fn reschedule_without_precondition(
        &self,
        id: impl Display,
        body: Value,
    ) -> Outcome<InterviewJson> {
        self.signed(self.api.put(format!("/api/interviews/{id}/slot")))
            .json(&body)
            .send()
            .await
    }

    pub async fn cancel(&self, id: impl Display, version: i64) -> Outcome<InterviewJson> {
        self.signed(self.api.post(format!("/api/interviews/{id}/cancel")))
            .if_match(version)
            .send()
            .await
    }

    pub async fn record_outcome(
        &self,
        id: impl Display,
        version: i64,
        outcome: &str,
        feedback: &str,
    ) -> Outcome<InterviewJson> {
        self.signed(self.api.put(format!("/api/interviews/{id}/outcome")))
            .if_match(version)
            .json(&json!({ "outcome": outcome, "feedback": feedback }))
            .send()
            .await
    }

    /// `pipeline` moves application `id` to `stage`, at `version`.
    pub async fn application_moved(
        &self,
        id: Uuid,
        candidate: Uuid,
        stage: &str,
        version: Version,
    ) {
        self.applications.moved(id, candidate, stage);
        publish_application(&self.ctx.pool(), id, candidate, stage, version).await;
    }
}

/// Every test's database starts as a copy of this: migrated and seeded.
pub const TEMPLATE: Template = Template::new("interviews", |pool| {
    Box::pin(async move {
        app_db::run_migrations(&pool, &[interviews::migrations()])
            .await
            .expect("migrate interviews");
        seed::standard(&pool).await.expect("seed interviews");
        publish_providers(&pool).await;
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

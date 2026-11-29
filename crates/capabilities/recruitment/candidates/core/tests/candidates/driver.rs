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
use candidates::{Candidate, CandidatesEndpoints, seed};
use candidates_api::events::v1;
use poem::EndpointExt;
use serde_json::{Value, json};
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
            other => panic!("unexpected error code {other}"),
        }
    }
}

pub type Outcome<T> = Result<T, Refusal>;

json_newtype!(pub CandidateJson);

impl From<Candidate> for CandidateJson {
    /// Version `1`: seeded and freshly-registered candidates are always at it.
    fn from(c: Candidate) -> Self {
        Self(json!({
            "id": c.id().to_string(),
            "name": c.name(),
            "email": c.email(),
            "skills": c.skills(),
            "seniority": c.seniority().as_str(),
            "location": c.location(),
            "remotePreference": c.remote_preference().as_str(),
            "salaryExpectation": c.salary_expectation(),
            "status": c.status().as_str(),
            "notes": c.notes(),
            "createdAt": c.created_at().to_rfc3339(),
            "version": "1",
        }))
    }
}

/// What a candidates event carries about `candidate`.
pub fn announced(c: &Candidate) -> EventPayload<v1::Candidate, NoContext> {
    EventPayload::new(v1::Candidate {
        id: c.id().as_uuid(),
        name: c.name().to_string(),
        email: c.email().map(str::to_string),
        skills: c.skills().to_vec(),
        seniority: c.seniority().as_str().to_string(),
        location: c.location().to_string(),
        remote_preference: c.remote_preference().as_str().to_string(),
        salary_expectation: c.salary_expectation(),
        status: c.status().as_str().to_string(),
    })
}

/// A whole profile as the API takes it, for a test to change what it's about.
pub fn profile(name: &str) -> Value {
    json!({
        "name": name,
        "email": "new@example.com",
        "skills": ["Go", " go ", "Terraform"],
        "seniority": "mid",
        "location": " Leeds ",
        "remotePreference": "hybrid",
        "salaryExpectation": 60000,
        "status": "active",
        "notes": "Met at a meetup.",
    })
}

pub type CandidatesPage = Page<CandidateJson>;

/// The role every signed-in user has (ADR 0040), which candidates' default grants name.
pub const USER: &str = "user";

pub struct Candidates {
    api: TestApi,
    ctx: Context,
    worker: Worker,
    seeded_through: i64,
    verifier: JwtVerifier,
    /// The token later requests present, if any.
    caller: Mutex<Option<String>>,
}

impl Candidates {
    pub async fn seeded(pool: PgPool) -> Self {
        // Fixed after the seeds, so what a test creates is the newest.
        let clock = Arc::new(FixedClock::new(seed_time(24 * 60)));
        let policies = candidates::policies()
            .build()
            .expect("candidates' policies load");
        let authorizer =
            Authorizer::from_policies(&[policies]).expect("candidates' policies compile");
        let ctx = Context::new(pool, clock.clone()).with_authorizer(Arc::new(authorizer));
        let verifier = JwtVerifier::new("test-secret");
        let api = TestApi::new(CandidatesEndpoints, ctx.idempotency(), |app| {
            app.accept(candidates::provider(&ctx))
                .data(verifier.clone())
                .data(ctx.authorizer())
        });
        // Registered after the seeds, as `migrate` would.
        let handlers = candidates::handlers(&ctx);
        app_db::register_subscriptions(&ctx.pool(), clock.as_ref(), &handlers)
            .await
            .expect("register the subscriptions");
        let worker = ctx.worker(handlers);
        let seeded_through = worker.outbox_end().await.expect("read the outbox");
        let candidates = Self {
            api,
            ctx,
            worker,
            seeded_through,
            verifier,
            caller: Mutex::new(None),
        };
        candidates.sign_in_with_roles(&[USER]);
        candidates
    }

    /// The rule set the endpoints are served under.
    pub fn authorizer(&self) -> Arc<Authorizer> {
        self.ctx.authorizer()
    }

    /// The ids of the stored candidates `rows` holds, queried as the repository's
    /// list scopes it, through `C`'s columns.
    pub async fn ids_where<C: Columns>(&self, rows: Rows) -> Vec<uuid::Uuid> {
        let mut sql = QueryBuilder::new("SELECT id FROM candidates.candidate");
        app_db::push_scope::<C>(&mut sql, Clause::Where, &rows);
        sql.build_query_scalar()
            .fetch_all(&self.ctx.pool())
            .await
            .expect("query the candidates")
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

    /// Every `E` candidates has announced to other modules, oldest first, with the
    /// version of the candidate each announces.
    pub async fn announced<E: Event>(&self) -> Vec<(Version, PayloadOf<E>)> {
        self.worker
            .published_after::<E>(self.seeded_through)
            .await
            .expect("read the outbox")
            .into_iter()
            .map(|event| (Version::from_i64(event.entity_version), event.data))
            .collect()
    }

    pub async fn get(&self, id: impl Display) -> Outcome<CandidateJson> {
        self.signed(self.api.get(format!("/api/candidates/{id}")))
            .send()
            .await
    }

    pub async fn list(&self) -> CandidatesPage {
        self.list_with(&[])
            .await
            .expect("listing candidates never fails")
    }

    async fn list_with(&self, query: &[(&str, String)]) -> Outcome<CandidatesPage> {
        self.signed(self.api.get("/api/candidates").queries(query))
            .send()
            .await
    }

    pub async fn register(&self, profile: &Value) -> Outcome<CandidateJson> {
        self.signed(self.api.post("/api/candidates"))
            .json(profile)
            .send()
            .await
    }

    pub async fn update(
        &self,
        id: impl Display,
        version: i64,
        profile: &Value,
    ) -> Outcome<CandidateJson> {
        self.signed(self.api.put(format!("/api/candidates/{id}")))
            .if_match(version)
            .json(profile)
            .send()
            .await
    }

    pub async fn update_without_precondition(
        &self,
        id: impl Display,
        profile: &Value,
    ) -> Outcome<CandidateJson> {
        self.signed(self.api.put(format!("/api/candidates/{id}")))
            .json(profile)
            .send()
            .await
    }

    /// `query` as the API names it: `status`, `skill`, `q`, `sort`...
    pub async fn list_where(&self, query: &[(&str, &str)]) -> Outcome<CandidatesPage> {
        let query: Vec<_> = query.iter().map(|(k, v)| (*k, v.to_string())).collect();
        self.list_with(&query).await
    }
}

/// Every test's database starts as a copy of this: migrated and seeded.
pub const TEMPLATE: Template = Template::new("candidates", |pool| {
    Box::pin(async move {
        app_db::run_migrations(&pool, &[candidates::migrations()])
            .await
            .expect("migrate candidates");
        seed::standard(&pool).await.expect("seed candidates");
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
pub async fn seeded_directory(pool: PgPool) -> Arc<dyn candidates_api::CandidateDirectory> {
    candidates::directory(&Context::new(pool, Arc::new(app_domain::SystemClock)))
}

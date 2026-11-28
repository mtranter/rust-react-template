//! The only place in these tests that knows the transport (ADR 0004).

use app_authz::{Authorizer, Rows};
use app_db::{Clause, Columns, Worker};
use app_domain::{FixedClock, seed_time};
use app_events::Event;
use app_module::Context;
use app_persistence::{PendingEvent, Version};
use app_test_db::Template;
use app_web::testing::{Call, Page, Refused, TestApi};
use app_web::{Accept, JwtVerifier, json_newtype};
use candidates_api::events::v1 as candidates;
use chrono::TimeDelta;
use clients_api::events::v1 as clients;
use crm::{CrmEndpoints, seed};
use poem::EndpointExt;
use serde_json::{Value, json};
use sqlx::{PgPool, QueryBuilder};
use std::fmt::Display;
use std::sync::{Arc, Mutex};
use uuid::Uuid;

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    Invalid(Vec<String>),
    Malformed,
    NotSignedIn,
    Forbidden,
    NotFound,
    Conflict,
    PreconditionRequired,
    Stale,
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

json_newtype!(pub Record);

pub type Records = Page<Record>;

pub const USER: &str = "user";
/// Who the tests sign in as: the seeds' owner, so seeded tasks are "mine".
pub const ME: &str = seed::OWNER;

pub struct Crm {
    api: TestApi,
    ctx: Context,
    clock: Arc<FixedClock>,
    worker: Worker,
    seeded_through: i64,
    verifier: JwtVerifier,
    caller: Mutex<Option<String>>,
}

impl Crm {
    /// A day after the seeds: the seeded task, due the seeds' day, is overdue.
    pub async fn seeded(pool: PgPool) -> Self {
        let clock = Arc::new(FixedClock::new(seed_time(24 * 60)));
        let policies = crm::policies().build().expect("crm's policies load");
        let authorizer = Authorizer::from_policies(&[policies]).expect("crm's policies compile");
        let ctx = Context::new(pool, clock.clone()).with_authorizer(Arc::new(authorizer));
        let verifier = JwtVerifier::new("test-secret");
        let api = TestApi::new(CrmEndpoints, ctx.idempotency(), |app| {
            app.accept(crm::provider(&ctx))
                .data(verifier.clone())
                .data(ctx.authorizer())
        });
        let handlers = crm::handlers(&ctx);
        app_db::register_subscriptions(&ctx.pool(), clock.as_ref(), &handlers)
            .await
            .expect("register crm's subscriptions");
        let worker = ctx.worker(handlers);
        let seeded_through = worker.outbox_end().await.expect("read the outbox");
        let crm = Self {
            api,
            ctx,
            clock,
            worker,
            seeded_through,
            verifier,
            caller: Mutex::new(None),
        };
        crm.sign_in_as(ME, &[USER]);
        crm
    }

    pub fn authorizer(&self) -> Arc<Authorizer> {
        self.ctx.authorizer()
    }

    pub async fn ids_where<C: Columns>(&self, table: &str, rows: Rows) -> Vec<Uuid> {
        let mut sql = QueryBuilder::new(format!("SELECT r.id FROM {table} r"));
        app_db::push_scope::<C>(&mut sql, Clause::Where, &rows);
        sql.build_query_scalar()
            .fetch_all(&self.ctx.pool())
            .await
            .expect("query crm")
    }

    pub fn sign_in_as(&self, who: &str, roles: &[&str]) {
        self.ctx.authorizer().assign_in_memory(who, roles);
        let token = self.verifier.issue(who, 60).expect("issue token");
        *self.caller.lock().unwrap() = Some(token);
    }

    pub fn sign_out(&self) {
        *self.caller.lock().unwrap() = None;
    }

    pub fn later(&self, by: TimeDelta) {
        self.clock.advance(by);
    }

    fn signed<'c>(&self, call: Call<'c>) -> Call<'c> {
        match self.caller.lock().unwrap().as_ref() {
            Some(token) => call.bearer(token),
            None => call,
        }
    }

    pub async fn announced<E: Event>(&self) -> Vec<(Version, app_events::PayloadOf<E>)> {
        self.worker
            .published_after::<E>(self.seeded_through)
            .await
            .expect("read the outbox")
            .into_iter()
            .map(|event| (Version::from_i64(event.entity_version), event.data))
            .collect()
    }

    /// Runs what is due: events to the copies, and deferred jobs whose time has come.
    pub async fn run_pending_events(&self) {
        self.worker
            .run_until_idle()
            .await
            .expect("the worker reaches the database");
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

    /// `candidates` announcing a candidate registered.
    pub async fn candidate_registered(&self, id: Uuid, name: &str) {
        self.publish(PendingEvent::on::<candidates::CandidateTopic>(
            Version::FIRST,
            &candidates::Candidate {
                id,
                name: name.into(),
                email: None,
                skills: vec![],
                seniority: "mid".into(),
                location: "London".into(),
                remote_preference: "hybrid".into(),
                salary_expectation: None,
                status: "active".into(),
            },
            candidates::CandidateEvent::Registered,
        ))
        .await;
    }

    /// `clients` announcing a client with its contacts, at `version`.
    pub async fn client_announced(
        &self,
        version: i64,
        id: Uuid,
        name: &str,
        contacts: &[(Uuid, &str)],
    ) {
        self.publish(PendingEvent::on::<clients::ClientTopic>(
            Version::from_i64(version),
            &clients::Client {
                id,
                name: name.into(),
                industry: None,
                fee_basis_points: 2000,
                status: "active".into(),
                owner: None,
                contacts: contacts
                    .iter()
                    .map(|(id, name)| clients::Contact {
                        id: *id,
                        name: (*name).into(),
                        title: None,
                    })
                    .collect(),
            },
            if version == 1 {
                clients::ClientEvent::Created
            } else {
                clients::ClientEvent::Updated
            },
        ))
        .await;
    }

    pub async fn get(&self, path: impl Display) -> Outcome<Record> {
        self.signed(self.api.get(format!("/api/crm/{path}")))
            .send()
            .await
    }

    pub async fn list(&self, path: &str, query: &[(&str, &str)]) -> Outcome<Records> {
        let query: Vec<_> = query.iter().map(|(k, v)| (*k, v.to_string())).collect();
        self.signed(self.api.get(format!("/api/crm/{path}")).queries(&query))
            .send()
            .await
    }

    pub async fn post(&self, path: &str, body: Value) -> Outcome<Record> {
        self.signed(self.api.post(format!("/api/crm/{path}")))
            .json(&body)
            .send()
            .await
    }

    pub async fn put(&self, path: impl Display, version: i64, body: Value) -> Outcome<Record> {
        self.signed(self.api.put(format!("/api/crm/{path}")))
            .if_match(version)
            .json(&body)
            .send()
            .await
    }

    pub async fn put_without_precondition(
        &self,
        path: impl Display,
        body: Value,
    ) -> Outcome<Record> {
        self.signed(self.api.put(format!("/api/crm/{path}")))
            .json(&body)
            .send()
            .await
    }

    pub async fn delete(&self, path: impl Display, version: i64) -> Outcome<()> {
        self.signed(self.api.delete(format!("/api/crm/{path}")))
            .if_match(version)
            .send_empty()
            .await
    }

    pub async fn log_call(&self, subject: Value, summary: &str) -> Outcome<Record> {
        self.post(
            "activities",
            json!({ "subject": subject, "kind": "call", "summary": summary }),
        )
        .await
    }

    pub async fn create_task(&self, title: &str, due_on: &str) -> Outcome<Record> {
        self.post("tasks", json!({ "title": title, "dueOn": due_on }))
            .await
    }

    pub async fn open_lead(&self, company: &str) -> Outcome<Record> {
        self.post(
            "leads",
            json!({ "company": company, "estimatedValue": 20000 }),
        )
        .await
    }
}

pub fn candidate(id: Uuid) -> Value {
    json!({ "kind": "candidate", "id": id.to_string() })
}

pub fn contact(id: Uuid, client: Uuid) -> Value {
    json!({ "kind": "contact", "id": id.to_string(), "clientId": client.to_string() })
}

/// Every test's database starts as a copy of this: migrated and seeded.
pub const TEMPLATE: Template = Template::new("crm", |pool| {
    Box::pin(async move {
        app_db::run_migrations(&pool, &[crm::migrations()])
            .await
            .expect("migrate crm");
        seed::standard(&pool).await.expect("seed crm");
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

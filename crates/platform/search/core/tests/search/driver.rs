//! The only place in these tests that knows the transport (ADR 0004). It stubs the providers
//! as a read module's driver does: it publishes their events itself, as their seed data says,
//! and runs the worker that keeps search's copy (ADR 0036). Notes and users are seen as their
//! own policies decide, as the composed app would.

use app_authz::Authorizer;
use app_db::Worker;
use app_domain::{FixedClock, seed_time};
use app_embedder::Embedder;
use app_module::Context;
use app_persistence::{Handlers, PendingEvent, Version};
use app_test_db::Template;
use app_web::testing::{Refused, TestApi};
use app_web::{Accept, JwtVerifier};
use chrono::{DateTime, TimeDelta, Utc};
use notes_api::events::v1 as notes_events;
use poem::EndpointExt;
use search::{SearchEndpoints, Sources};
use serde::Deserialize;
use sqlx::PgPool;
use std::sync::Arc;
use ui_settings_api::events::v1 as ui_events;
use users_api::events::v1 as users_events;
use uuid::Uuid;

#[derive(Debug, PartialEq, Eq)]
pub enum Refusal {
    Malformed,
    Forbidden,
    Unavailable,
}

impl From<Refused> for Refusal {
    fn from(refused: Refused) -> Self {
        match refused.code.as_str() {
            "malformed_request" => Refusal::Malformed,
            "forbidden" => Refusal::Forbidden,
            "unavailable" => Refusal::Unavailable,
            other => panic!("unexpected error code {other}"),
        }
    }
}

#[derive(Debug, Clone, PartialEq, Eq, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Entry {
    pub id: String,
    pub concept: String,
    pub title: String,
    pub subtitle: Option<String>,
    pub app: String,
    pub route: String,
}

#[derive(Debug, Deserialize)]
struct Results {
    entries: Vec<Entry>,
}

pub fn sources() -> Sources {
    Sources::new()
        .from::<users_api::search::UserSearch>("search.users")
        .from::<notes_api::search::NoteSearch>("search.notes")
}

pub struct Search {
    api: TestApi,
    ctx: Context,
    clock: Arc<FixedClock>,
    worker: Worker,
    verifier: JwtVerifier,
    caller: std::sync::Mutex<String>,
}

impl Search {
    /// Added to an app whose providers had already published every seeded user and note, so
    /// its copy starts from their backfill; caught up, embedding with `app_embedder::Fake`.
    pub async fn seeded(pool: PgPool) -> Self {
        Self::with_embedder(pool, Some(Arc::new(app_embedder::Fake))).await
    }

    pub async fn with_embedder(pool: PgPool, embedder: Option<Arc<dyn Embedder>>) -> Self {
        let search = Self::added_after_the_seeds(pool, embedder).await;
        search.run_pending_events().await;
        search
    }

    /// As [`seeded`](Self::seeded), before its worker has run: its copy hasn't caught up.
    pub async fn added_after_the_seeds(pool: PgPool, embedder: Option<Arc<dyn Embedder>>) -> Self {
        let clock = Arc::new(FixedClock::new(seed_time(24 * 60)));
        let policies = [
            search::policies().build().expect("search's policies load"),
            notes::policies().build().expect("notes' policies load"),
            users::policies().build().expect("users' policies load"),
        ];
        let authorizer = Authorizer::from_policies(&policies).expect("the policies compile");
        let ctx = Context::new(pool, clock.clone()).with_authorizer(Arc::new(authorizer));
        let verifier = JwtVerifier::new("test-secret");
        let handlers = search::handlers(&ctx, &sources(), embedder.clone());
        let search = Self {
            api: TestApi::new(SearchEndpoints, ctx.idempotency(), |app| {
                app.accept(search::provider(&ctx, &sources(), embedder))
                    .data(verifier.clone())
                    .data(ctx.authorizer())
            }),
            worker: ctx.worker(handlers),
            ctx,
            clock,
            verifier,
            caller: std::sync::Mutex::new(users_api::seed::USER_ID_ALICE.to_string()),
        };
        for user in [users_api::seed::alice(), users_api::seed::bob()] {
            search
                .user_registered(&user.id, &user.display_name, &user.email)
                .await;
        }
        for note in [
            notes_api::seed::alices_note(),
            notes_api::seed::bobs_note(),
            notes_api::seed::orphaned_note(),
        ] {
            search
                .publish_note(
                    note.id,
                    note.author_id,
                    &note.title,
                    note.created_at,
                    1,
                    notes_events::NoteEvent::Created,
                )
                .await;
        }
        search
            .ctx
            .worker(Handlers::new())
            .relay()
            .await
            .expect("relay the providers' events");
        let handlers =
            search::handlers(&search.ctx, &sources(), Some(Arc::new(app_embedder::Fake)));
        app_db::register_subscriptions(&search.ctx.pool(), search.ctx.clock().as_ref(), &handlers)
            .await
            .expect("register search's subscriptions");
        app_db::register_schedules(&search.ctx.pool(), search.ctx.clock().as_ref(), &handlers)
            .await
            .expect("register search's schedules");
        search
    }

    pub fn pool(&self) -> PgPool {
        self.ctx.pool()
    }

    /// Delivers the events published so far, and runs the embedding due, as the worker would.
    pub async fn run_pending_events(&self) {
        self.worker
            .run_until_idle()
            .await
            .expect("the worker reaches the database");
    }

    pub fn later(&self, by: TimeDelta) {
        self.clock.advance(by);
    }

    pub fn now(&self) -> DateTime<Utc> {
        use app_domain::Clock;
        self.clock.now()
    }

    /// Later searches are `user`'s, holding `roles` too.
    pub fn sign_in_as(&self, user: impl ToString, roles: &[&str]) {
        let user = user.to_string();
        self.ctx.authorizer().assign_in_memory(&user, roles);
        *self.caller.lock().unwrap() = user;
    }

    pub async fn user_registered(&self, id: &Uuid, name: &str, email: &str) {
        self.publish(PendingEvent::on::<users_events::UserTopic>(
            Version::from_i64(1),
            &users_events::User {
                id: *id,
                email: email.into(),
                display_name: name.into(),
            },
            users_events::UserEvent::Registered,
        ))
        .await;
    }

    pub async fn user_renamed(&self, id: &Uuid, name: &str, email: &str, version: i64) {
        self.publish(PendingEvent::on::<users_events::UserTopic>(
            Version::from_i64(version),
            &users_events::User {
                id: *id,
                email: email.into(),
                display_name: name.into(),
            },
            users_events::UserEvent::DisplayNameChanged,
        ))
        .await;
        self.run_pending_events().await;
    }

    /// A note written now, by `author`.
    pub async fn note_written(&self, author: Uuid, title: &str) -> Uuid {
        let id = Uuid::new_v4();
        self.publish_note(
            id,
            author,
            title,
            self.now(),
            1,
            notes_events::NoteEvent::Created,
        )
        .await;
        id
    }

    pub async fn note_retitled(&self, id: Uuid, author: Uuid, title: &str, version: i64) {
        self.publish_note(
            id,
            author,
            title,
            self.now(),
            version,
            notes_events::NoteEvent::Edited,
        )
        .await;
        self.run_pending_events().await;
    }

    pub async fn note_deleted(&self, id: Uuid, author: Uuid, title: &str, version: i64) {
        self.publish_note(
            id,
            author,
            title,
            self.now(),
            version,
            notes_events::NoteEvent::Deleted,
        )
        .await;
        self.run_pending_events().await;
    }

    pub async fn publish_note(
        &self,
        id: Uuid,
        author: Uuid,
        title: &str,
        created_at: DateTime<Utc>,
        version: i64,
        event: notes_events::NoteEvent,
    ) {
        self.publish(PendingEvent::on::<notes_events::NoteTopic>(
            Version::from_i64(version),
            &notes_events::Note {
                id,
                author_id: author,
                title: title.into(),
                body: String::new(),
                archived_at: None,
                items: Vec::new(),
                created_at: Some(created_at),
            },
            event,
        ))
        .await;
    }

    /// An admin hiding `apps` on UI settings › Apps.
    pub async fn apps_hidden(&self, apps: &[&str], version: i64) {
        self.publish(PendingEvent::on::<ui_events::AppVisibilityTopic>(
            Version::from_i64(version),
            &ui_events::AppVisibility {
                hidden: apps.iter().map(|a| (*a).to_owned()).collect(),
                updated_at: self.now(),
                updated_by: "admin".into(),
            },
            ui_events::AppVisibilityEvent::Updated,
        ))
        .await;
        self.run_pending_events().await;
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

    pub async fn find(&self, q: &str) -> Result<Vec<Entry>, Refusal> {
        let user = self.caller.lock().unwrap().clone();
        let token = self.verifier.issue(user, 60).expect("issue token");
        self.api
            .get("/api/search")
            .bearer(token)
            .query("q", q)
            .send::<Results, Refusal>()
            .await
            .map(|r| r.entries)
    }

    /// The titles found for `q`, best first.
    pub async fn titles(&self, q: &str) -> Vec<String> {
        self.find(q)
            .await
            .expect("searching never fails")
            .into_iter()
            .map(|e| e.title)
            .collect()
    }
}

/// Every test's database starts as a copy of this: search migrated, its copy empty.
pub const TEMPLATE: Template = Template::new("search", |pool| {
    Box::pin(async move {
        app_db::run_migrations(&pool, &[search::migrations()])
            .await
            .expect("migrate search");
    })
});

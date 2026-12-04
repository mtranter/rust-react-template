//! The only place in these tests that knows the transport (ADR 0004). It
//! stubs the providers: it publishes their events itself, as notes, users and
//! ui-settings would, and runs the worker that keeps search's copy.

use app_authz::Authorizer;
use app_db::Worker;
use app_domain::{FixedClock, seed_time};
use app_embedder::Embedder;
use app_error::AppError;
use app_module::Context;
use app_persistence::{Handlers, PendingEvent, Version};
use app_test_db::Template;
use app_web::testing::{Refused, TestApi};
use app_web::{Accept, JwtVerifier};
use notes_api::events::v1 as notes_events;
use poem::EndpointExt;
use search::{LoadEmbedder, SearchEndpoints, Sources};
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

#[derive(Debug, Clone, Deserialize, PartialEq, Eq)]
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
pub struct Results {
    pub entries: Vec<Entry>,
}

impl Results {
    pub fn titles(&self) -> Vec<&str> {
        self.entries.iter().map(|e| e.title.as_str()).collect()
    }
}

pub fn sources() -> Sources {
    Sources::new()
        .from::<users_api::search::UserSearch>("search.users")
        .from::<notes_api::search::NoteSearch>("search.notes")
}

/// Which embedder the copy and the queries use.
#[derive(Clone, Copy)]
pub enum Model {
    /// Hash-derived vectors: meaning plays no part, but every path runs.
    Fake,
    /// The real one, from the local cache, as production runs it.
    Local,
    /// Its files can't be loaded: search still answers by words.
    Missing,
}

impl Model {
    fn loader(self) -> LoadEmbedder {
        match self {
            Model::Fake => Arc::new(|| Ok(Arc::new(app_embedder::Fake) as Arc<dyn Embedder>)),
            Model::Local => Arc::new(|| app_embedder::shared().map_err(AppError::internal)),
            Model::Missing => Arc::new(|| Err(AppError::unavailable("no model files"))),
        }
    }
}

pub struct Search {
    api: TestApi,
    ctx: Context,
    worker: Worker,
    verifier: JwtVerifier,
    embedder: LoadEmbedder,
}

pub const ALICE: Uuid = users_api::seed::USER_ID_ALICE;
pub const BOB: Uuid = users_api::seed::USER_ID_BOB;

/// Policies as the server composes them: search's own, and the owning
/// resources' (`note`, `user`) with their default grants, whose scopes decide
/// what each caller finds.
fn authorizer() -> Authorizer {
    let mut policies = vec![search::policies().build().expect("search's policies load")];
    policies.push(owner_policies());
    let grants: Vec<_> = policies
        .iter()
        .flat_map(|p| p.default_grants().to_vec())
        .collect();
    let compiled = app_authz::RuleSet::compile(&policies, &grants).expect("policies compile");
    Authorizer::new(compiled.rule_set)
}

/// `notes`' and `users`' resources, as their policies declare them: a stand-in
/// with their attributes, so this crate needs no module core.
fn owner_policies() -> app_authz::Policies {
    app_authz::Policies::builder("owners")
        .capability(app_authz::PolicyFile::new(
            "capability.yaml",
            "id: notes\nlabel: Notes\n",
        ))
        .resource::<NoteLike>(app_authz::PolicyFile::new(
            "note.yaml",
            r#"apiVersion: auth.flagrante.io/v1
resourcePolicy:
  resource: note
  version: default
  importDerivedRoles: [notes_scopes]
  rules: []
"#,
        ))
        .resource::<UserLike>(app_authz::PolicyFile::new(
            "user.yaml",
            r#"apiVersion: auth.flagrante.io/v1
resourcePolicy:
  resource: user
  version: default
  rules: []
"#,
        ))
        .derived_roles(app_authz::PolicyFile::new(
            "scopes.yaml",
            r#"apiVersion: auth.flagrante.io/v1
derivedRoles:
  name: notes_scopes
  definitions:
    - name: author
      parentRoles: ["*"]
      condition:
        match:
          expr: R.attr.authorId == P.id
"#,
        ))
        .default_grants(app_authz::PolicyFile::new(
            "grants.yaml",
            r#"apiVersion: auth.flagrante.io/v1
defaultGrants:
  - { role: user, resource: note, actions: [view], scope: author }
  - { role: admin, resource: note, actions: ["*"] }
  - { role: user, resource: user, actions: [view] }
  - { role: admin, resource: user, actions: ["*"] }
"#,
        ))
        .build()
        .expect("the owners' policies load")
}

pub struct NoteLike;
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "camelCase")]
pub enum NoteLikeAction {
    View,
}
impl app_authz::Resource for NoteLike {
    const KIND: &'static str = "note";
    const ATTRS: &'static [&'static str] = &["authorId", "archived"];
    type Action = NoteLikeAction;
    fn attr(&self, _: &str) -> Option<app_authz::Value> {
        None
    }
}

pub struct UserLike;
#[derive(Debug, Clone, Copy, PartialEq, Eq, strum::VariantArray, strum::IntoStaticStr)]
#[strum(serialize_all = "camelCase")]
pub enum UserLikeAction {
    View,
}
impl app_authz::Resource for UserLike {
    const KIND: &'static str = "user";
    const ATTRS: &'static [&'static str] = &["id"];
    type Action = UserLikeAction;
    fn attr(&self, _: &str) -> Option<app_authz::Value> {
        None
    }
}

impl Search {
    /// Users Alice and Bob and the seeded notes published before search was
    /// added; caught up and embedded.
    pub async fn seeded(pool: PgPool) -> Self {
        Self::with_model(pool, Model::Fake).await
    }

    pub async fn with_model(pool: PgPool, model: Model) -> Self {
        let search = Self::empty(pool, model).await;
        for user in [users_api::seed::alice(), users_api::seed::bob()] {
            search.publish(user_event(&user, 1, users_events::UserEvent::Registered)).await;
        }
        for note in [
            notes_api::seed::alices_note(),
            notes_api::seed::bobs_note(),
            notes_api::seed::orphaned_note(),
        ] {
            search
                .publish(note_event(note.id, note.author_id, &note.title, 1, notes_events::NoteEvent::Created))
                .await;
        }
        search.start().await;
        search
    }

    /// Nothing published yet.
    pub async fn empty(pool: PgPool, model: Model) -> Self {
        let clock = Arc::new(FixedClock::new(seed_time(24 * 60)));
        let ctx = Context::new(pool, clock).with_authorizer(Arc::new(authorizer()));
        let verifier = JwtVerifier::new("test-secret");
        let embedder = model.loader();
        let loader = embedder.clone();
        let api_ctx = ctx.clone();
        Self {
            api: TestApi::new(SearchEndpoints, ctx.idempotency(), move |app| {
                app.accept(search::provider(&api_ctx, sources(), loader.clone()))
                    .data(verifier_for_api())
                    .data(api_ctx.authorizer())
            }),
            worker: ctx.worker(search::handlers(&ctx, &sources(), embedder.clone())),
            ctx,
            verifier,
            embedder,
        }
    }

    /// Registers search's subscriptions over what was already published, as
    /// `migrate` would on adding it, then catches up and embeds.
    pub async fn start(&self) {
        self.register().await;
        self.settle().await;
    }

    /// As `migrate` would on adding search, without delivering anything.
    pub async fn register(&self) {
        self.relay().await;
        app_db::register_subscriptions(
            &self.ctx.pool(),
            self.ctx.clock().as_ref(),
            &search::handlers(&self.ctx, &sources(), self.embedder.clone()),
        )
        .await
        .expect("register search's subscriptions");
    }

    async fn relay(&self) {
        self.ctx
            .worker(Handlers::new())
            .relay()
            .await
            .expect("relay the providers' events");
    }

    /// Delivers everything published, then embeds what changed.
    pub async fn settle(&self) {
        self.deliver().await;
        self.embed().await;
    }

    /// Delivers everything published, embedding nothing.
    pub async fn deliver(&self) {
        self.worker.run_until_idle().await.expect("the worker reaches the database");
    }

    /// How many entries it embedded; none without a model.
    pub async fn embed(&self) -> usize {
        search::Embedding::new(self.ctx.pool(), self.embedder.clone())
            .embed_pending()
            .await
            .unwrap_or(0)
    }

    pub async fn publish(&self, event: PendingEvent) {
        let mut tx = self.ctx.transactions().begin().await.expect("begin");
        self.ctx.publisher().publish(&mut tx, event).await.expect("publish");
        tx.commit().await.expect("commit");
    }

    pub async fn note(&self, id: Uuid, author: Uuid, title: &str, version: i64) {
        let event = if version == 1 {
            notes_events::NoteEvent::Created
        } else {
            notes_events::NoteEvent::Edited
        };
        self.publish(note_event(id, author, title, version, event)).await;
    }

    pub async fn note_deleted(&self, id: Uuid, author: Uuid, version: i64) {
        self.publish(note_event(id, author, "", version, notes_events::NoteEvent::Deleted))
            .await;
    }

    pub async fn user(&self, id: Uuid, name: &str, version: i64) {
        let event = if version == 1 {
            users_events::UserEvent::Registered
        } else {
            users_events::UserEvent::DisplayNameChanged
        };
        let user = users_events::User {
            id,
            email: format!("{}@example.com", name.to_lowercase().replace(' ', ".")),
            display_name: name.into(),
        };
        self.publish(PendingEvent::on::<users_events::UserTopic>(Version::from_i64(version), &user, event))
            .await;
    }

    pub async fn apps_hidden(&self, apps: &[&str], version: i64) {
        let visibility = ui_events::AppVisibility {
            hidden: apps.iter().map(|a| (*a).to_owned()).collect(),
            updated_at: seed_time(0),
            updated_by: "admin".into(),
        };
        self.publish(PendingEvent::on::<ui_events::AppVisibilityTopic>(
            Version::from_i64(version),
            &visibility,
            ui_events::AppVisibilityEvent::Updated,
        ))
        .await;
    }

    pub fn pool(&self) -> PgPool {
        self.ctx.pool()
    }

    /// As `who`, a `user`.
    pub async fn as_user(&self, who: Uuid, q: &str) -> Result<Results, Refusal> {
        let token = self.verifier.issue(who.to_string(), 60).expect("issue token");
        self.api
            .get("/api/search")
            .bearer(token)
            .queries(&[("q", q.to_owned())])
            .send()
            .await
    }

    pub async fn without_query(&self) -> Option<Refusal> {
        let token = self.verifier.issue(ALICE.to_string(), 60).expect("issue token");
        self.api
            .get("/api/search")
            .bearer(token)
            .send::<Results, Refusal>()
            .await
            .err()
    }

    /// The plan of the query `who` would run for `q`.
    pub async fn explain(&self, who: Uuid, q: &str) -> String {
        let principal = self.ctx.authorizer().principal(&who.to_string());
        search::explain(&self.ctx.pool(), &self.ctx.authorizer(), &sources(), &principal, q)
            .await
            .expect("explain")
    }

    /// As Alice.
    pub async fn find(&self, q: &str) -> Results {
        self.as_user(ALICE, q).await.expect("searching never fails")
    }

    /// As an `admin`, who may view every note.
    pub async fn as_admin(&self, q: &str) -> Results {
        self.ctx.authorizer().assign_in_memory("the-admin", &["admin"]);
        let token = self.verifier.issue("the-admin", 60).expect("issue token");
        self.api
            .get("/api/search")
            .bearer(token)
            .queries(&[("q", q.to_owned())])
            .send::<Results, Refusal>()
            .await
            .expect("searching never fails")
    }
}

fn verifier_for_api() -> JwtVerifier {
    JwtVerifier::new("test-secret")
}

fn user_event(user: &users_api::v1::User, version: i64, event: users_events::UserEvent) -> PendingEvent {
    PendingEvent::on::<users_events::UserTopic>(
        Version::from_i64(version),
        &users_events::User {
            id: user.id,
            email: user.email.clone(),
            display_name: user.display_name.clone(),
        },
        event,
    )
}

pub fn note_event(
    id: Uuid,
    author: Uuid,
    title: &str,
    version: i64,
    event: notes_events::NoteEvent,
) -> PendingEvent {
    PendingEvent::on::<notes_events::NoteTopic>(
        Version::from_i64(version),
        &notes_events::Note {
            id,
            author_id: author,
            title: title.into(),
            body: String::new(),
            archived_at: None,
            items: Vec::new(),
            created_at: Some(seed_time(0)),
        },
        event,
    )
}

/// Every test's database starts as a copy of this: search migrated, empty.
pub const TEMPLATE: Template = Template::new("search", |pool| {
    Box::pin(async move {
        app_db::run_migrations(&pool, &[search::migrations()])
            .await
            .expect("migrate search");
    })
});

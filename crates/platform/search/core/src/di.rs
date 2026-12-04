// Naming the pool to wire the finder is this module's DI seam (ADR 0007).
#![allow(clippy::disallowed_types)]

use crate::application::{Search, SearchService};
use crate::db::migrations::migrations;
use crate::db::{EmbedEntries, Embeds, HIDDEN_APPS, HiddenApps, PgFinder, Sources};
use crate::web::OPERATIONS;
use app_authz::{Policies, PoliciesBuilder, policy_file};
use app_db::Projecting;
use app_embedder::Embedder;
use app_module::{Context, Module};
use app_persistence::Handlers;
use app_web::Provide;
use std::sync::Arc;
use ui_settings_api::events::v1::AppVisibilityTopic;

pub struct SearchProvider(SearchService);

pub fn provider(
    ctx: &Context,
    sources: &Sources,
    embedder: Option<Arc<dyn Embedder>>,
) -> SearchProvider {
    let queues: Vec<&'static str> = sources
        .queues
        .iter()
        .copied()
        .chain([HIDDEN_APPS])
        .collect();
    SearchProvider(SearchService::new(
        Arc::new(PgFinder::new(ctx.pool(), queues.leak())),
        ctx.authorizer(),
        embedder,
        sources.scopes.clone().into(),
    ))
}

impl Provide for SearchProvider {
    type Data = SearchService;

    fn build(self) -> SearchService {
        self.0
    }
}

/// The projections of every sources topic and of the hidden Apps, from the earliest each
/// holds, and with an embedder, the schedule embedding what changed.
pub fn handlers(
    _ctx: &Context,
    sources: &Sources,
    embedder: Option<Arc<dyn Embedder>>,
) -> Handlers {
    let handlers = sources
        .subscribe(Handlers::new())
        .project::<AppVisibilityTopic>(HIDDEN_APPS, HiddenApps);
    match embedder {
        Some(embedder) => handlers.every::<EmbedEntries>(Embeds(embedder)),
        None => handlers,
    }
}

/// The `search` resource, every signed-in user's by default (ADR 0040, 0058).
pub fn policies() -> PoliciesBuilder {
    Policies::builder("search")
        .capability(policy_file!("../capability.yaml"))
        .resource::<Search>(policy_file!("policies/search.yaml"))
        .default_grants(policy_file!("policies/default_grants.yaml"))
        .labels(policy_file!("policies/labels.yaml"))
}

/// The process's embedder: the local model, loaded once. Without it (not fetched: run
/// `scripts/fetch-embedder-model.sh`) search still answers, ranking by spelling and words only.
fn shared_embedder() -> Option<Arc<dyn Embedder>> {
    app_embedder::shared()
        .inspect_err(|err| tracing::warn!(error = %err, "search ranks without meaning"))
        .ok()
}

/// `sources` lists the Modules' mappers (ADR 0058). No seed: everything it holds is a copy,
/// filled from the providers' events (ADR 0036).
pub fn module(sources: fn() -> Sources) -> Module {
    Module::new(move |ctx: &Context| provider(ctx, &sources(), shared_embedder()))
        .with_policies(policies)
        .performing(OPERATIONS)
        .with_handlers(move |ctx| handlers(ctx, &sources(), shared_embedder()))
        .with_migrations(migrations())
}

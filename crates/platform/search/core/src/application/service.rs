use super::{Finder, Found, Query, Search, SearchAction, Visible};
use app_authz::{Authorizer, Filter, Plan, Principal};
use app_embedder::Embedder;
use app_error::{AppError, AppResult};
use std::sync::Arc;

/// Shorter queries find nothing: one character matches too much to rank.
pub const MIN_CHARS: usize = 2;
/// Shorter queries skip the vector ranking: a few letters mean nothing to a model.
pub const VECTOR_MIN_CHARS: usize = 4;
const PER_CONCEPT: i64 = 5;
const LIMIT: i64 = 20;

#[derive(Clone)]
pub struct SearchService {
    finder: Arc<dyn Finder>,
    authorizer: Arc<Authorizer>,
    embedder: Option<Arc<dyn Embedder>>,
    /// The resource and action of each mapper's entries.
    scopes: Arc<[(&'static str, &'static str)]>,
}

impl SearchService {
    pub fn new(
        finder: Arc<dyn Finder>,
        authorizer: Arc<Authorizer>,
        embedder: Option<Arc<dyn Embedder>>,
        scopes: Arc<[(&'static str, &'static str)]>,
    ) -> Self {
        Self {
            finder,
            authorizer,
            embedder,
            scopes,
        }
    }

    pub async fn search(&self, principal: &Principal, q: &str) -> AppResult<Vec<Found>> {
        self.authorizer
            .authorize::<Search>(principal, SearchAction::Search)?;
        let text = q.trim().to_lowercase();
        if text.chars().count() < MIN_CHARS {
            return Ok(Vec::new());
        }
        let rules = self.authorizer.current();
        let visible: Vec<Visible> = self
            .scopes
            .iter()
            .filter_map(|&(resource, action)| {
                let filter = match rules.plan_named(principal, resource, action) {
                    Plan::Allowed => Filter::True,
                    Plan::Denied => return None,
                    Plan::Where(filter) => filter,
                };
                Some(Visible {
                    resource,
                    action,
                    filter,
                })
            })
            .collect();
        if visible.is_empty() {
            return Ok(Vec::new());
        }
        let embedding = match &self.embedder {
            Some(embedder) if text.chars().count() >= VECTOR_MIN_CHARS => {
                embed(embedder.clone(), text.clone()).await
            }
            _ => None,
        };
        self.finder
            .find(&Query {
                text,
                visible,
                embedding,
                per_concept: PER_CONCEPT,
                limit: LIMIT,
            })
            .await
    }
}

/// A failing model costs the query its vector ranking, not its answer.
async fn embed(embedder: Arc<dyn Embedder>, text: String) -> Option<Vec<f32>> {
    let embedded = tokio::task::spawn_blocking(move || embedder.embed(&[text.as_str()]))
        .await
        .map_err(AppError::internal);
    match embedded {
        Ok(Ok(mut vectors)) => vectors.pop(),
        Ok(Err(err)) => {
            tracing::warn!(error = %err, "embedding the query failed");
            None
        }
        Err(err) => {
            tracing::warn!(error = %err, "embedding the query panicked");
            None
        }
    }
}

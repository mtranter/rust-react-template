use app_db::{Project, Projecting, conn};
use app_error::{AppError, AppResult};
use app_events::{Subscribable, Topic, TopicEnvelope};
use app_persistence::{Handlers, Tx};
use app_search::{SearchEntry, SearchMapper};
use async_trait::async_trait;
use serde_json::{Map, Value};
use std::marker::PhantomData;
use std::sync::Arc;

type Subscribe = Arc<dyn Fn(Handlers) -> Handlers + Send + Sync>;

/// The Modules whose roots the action bar finds: each a [`SearchMapper`] in its `-api`, over a
/// topic it already publishes, projected from the earliest by a queue of its own (ADR 0058).
#[derive(Clone, Default)]
pub struct Sources {
    pub(crate) queues: Vec<&'static str>,
    pub(crate) scopes: Vec<(&'static str, &'static str)>,
    subscribe: Vec<Subscribe>,
}

impl Sources {
    pub fn new() -> Self {
        Self::default()
    }

    /// `queue` (`search.<module>_<root>s`) names the projection forever: a new shape of entry
    /// is a new queue beside the old.
    pub fn from<M>(mut self, queue: &'static str) -> Self
    where
        M: SearchMapper,
        M::Topic: Subscribable<Envelope = TopicEnvelope<M::Topic>>,
    {
        self.queues.push(queue);
        if !self.scopes.contains(&(M::RESOURCE, M::ACTION)) {
            self.scopes.push((M::RESOURCE, M::ACTION));
        }
        self.subscribe.push(Arc::new(move |handlers: Handlers| {
            handlers.project::<M::Topic>(queue, EntryRows::<M>(PhantomData))
        }));
        self
    }

    pub(crate) fn subscribe(&self, handlers: Handlers) -> Handlers {
        self.subscribe.iter().fold(handlers, |h, s| s(h))
    }
}

struct EntryRows<M>(PhantomData<fn() -> M>);

#[async_trait]
impl<M: SearchMapper> Project<M::Topic> for EntryRows<M> {
    fn removes(&self, event: &<M::Topic as Topic>::Event) -> bool {
        M::removes(event)
    }

    async fn put(&self, tx: &mut Tx, event: &TopicEnvelope<M::Topic>) -> AppResult<()> {
        match M::entry(&event.entity, event.time) {
            Some(entry) => write(tx, &event.key, &entry).await,
            None => remove(tx, &event.key).await,
        }
    }

    async fn remove(&self, tx: &mut Tx, key: &str) -> AppResult<()> {
        remove(tx, key).await
    }
}

fn attrs(entry: &SearchEntry) -> Value {
    let attrs: Map<String, Value> = entry
        .scope
        .attrs
        .iter()
        .map(|(name, value)| {
            let value = value.clone().map_or(Value::Null, Value::String);
            ((*name).to_owned(), value)
        })
        .collect();
    Value::Object(attrs)
}

async fn write(tx: &mut Tx, key: &str, entry: &SearchEntry) -> AppResult<()> {
    let related: Vec<String> = entry.related.iter().map(ToString::to_string).collect();
    sqlx::query!(
        r#"
        INSERT INTO search.entry AS e (id, concept, title, subtitle, keywords, related,
            related_titles, scope_resource, scope_action, scope_attrs, app, route, updated_at)
        VALUES ($1, $2, $3, $4, $5, $6,
            coalesce((SELECT string_agg(r.title, ' ' ORDER BY r.id) FROM search.entry r
                      WHERE r.id = ANY($6) AND r.id <> $1), ''),
            $7, $8, $9, $10, $11, $12)
        ON CONFLICT (id) DO UPDATE SET
            concept = EXCLUDED.concept, title = EXCLUDED.title, subtitle = EXCLUDED.subtitle,
            keywords = EXCLUDED.keywords, related = EXCLUDED.related,
            related_titles = EXCLUDED.related_titles, scope_resource = EXCLUDED.scope_resource,
            scope_action = EXCLUDED.scope_action, scope_attrs = EXCLUDED.scope_attrs,
            app = EXCLUDED.app, route = EXCLUDED.route, updated_at = EXCLUDED.updated_at
        "#,
        key,
        entry.concept,
        entry.title,
        entry.subtitle,
        entry.keywords.join(" "),
        &related,
        entry.scope.resource,
        entry.scope.action,
        attrs(entry),
        entry.app,
        entry.route,
        entry.updated_at,
    )
    .execute(conn(tx))
    .await
    .map_err(AppError::internal)?;
    refresh_relating(tx, key).await
}

async fn remove(tx: &mut Tx, key: &str) -> AppResult<()> {
    sqlx::query!("DELETE FROM search.entry WHERE id = $1", key)
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
    refresh_relating(tx, key).await
}

/// The entries naming `key` among their related ones take its title as it now is.
async fn refresh_relating(tx: &mut Tx, key: &str) -> AppResult<()> {
    sqlx::query!(
        r#"
        UPDATE search.entry e SET related_titles = coalesce(
            (SELECT string_agg(r.title, ' ' ORDER BY r.id) FROM search.entry r
             WHERE r.id = ANY(e.related) AND r.id <> e.id), '')
        WHERE $1 = ANY(e.related)
        "#,
        key,
    )
    .execute(conn(tx))
    .await
    .map_err(AppError::internal)?;
    Ok(())
}

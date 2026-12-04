use app_db::{Project, conn};
use app_error::{AppError, AppResult};
use app_events::{Topic, TopicEnvelope};
use app_search::{SearchEntry, SearchMapper};
use app_persistence::Tx;
use async_trait::async_trait;
use sqlx::AssertSqlSafe;
use std::marker::PhantomData;
use ui_settings_api::events::v1::{AppVisibilityEvent, AppVisibilityTopic};
use uuid::Uuid;

pub const COPY_HIDDEN_APPS: &str = "search.copy_hidden_apps";

fn id(key: &str) -> AppResult<Uuid> {
    Uuid::parse_str(key).map_err(AppError::internal)
}

/// The entries one mapper makes of its topic's roots. Keyed by topic as well
/// as id: two topics' ids needn't differ.
pub struct EntryRows<M> {
    topic: &'static str,
    mapper: PhantomData<fn() -> M>,
}

impl<M> EntryRows<M> {
    pub fn new(topic: &'static str) -> Self {
        Self {
            topic,
            mapper: PhantomData,
        }
    }
}

/// What is embedded and searched beside the title: one string, so its hash
/// says whether the embedding is stale.
const EMBEDDED: &str = "title || ' ' || keywords || ' ' || related_text";

#[async_trait]
impl<M: SearchMapper> Project<M::Topic> for EntryRows<M> {
    fn removes(&self, event: &<M::Topic as Topic>::Event) -> bool {
        M::removes(event)
    }

    async fn put(&self, tx: &mut Tx, event: &TopicEnvelope<M::Topic>) -> AppResult<()> {
        let key = id(&event.key)?;
        match M::entry(&event.entity, event.time) {
            Some(entry) => write(tx, self.topic, key, &entry).await,
            None => self.remove(tx, &event.key).await,
        }
    }

    async fn remove(&self, tx: &mut Tx, key: &str) -> AppResult<()> {
        let key = id(key)?;
        sqlx::query!(
            "DELETE FROM search.entry WHERE topic = $1 AND id = $2",
            self.topic,
            key
        )
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
        relate(tx, key).await
    }
}

async fn write(tx: &mut Tx, topic: &str, key: Uuid, entry: &SearchEntry) -> AppResult<()> {
    let attrs: serde_json::Map<String, serde_json::Value> = entry
        .scope
        .attrs
        .iter()
        .map(|(k, v)| ((*k).to_owned(), v.clone().into()))
        .collect();
    let keywords = entry.keywords.join(" ");
    // The embedding is kept while the text it was made of is unchanged.
    sqlx::query(
        r#"
        INSERT INTO search.entry AS e (
            topic, id, concept, title, subtitle, keywords, related, related_text,
            scope_resource, scope_action, scope_attrs, app, route, updated_at, text_hash
        )
        SELECT $1, $2, $3, $4, $5, $6, $7,
               COALESCE((SELECT string_agg(r.title, ' ' ORDER BY r.title)
                         FROM search.entry r WHERE r.id = ANY($7)), ''),
               $8, $9, $10, $11, $12, $13, ''
        ON CONFLICT (topic, id) DO UPDATE
        SET concept = EXCLUDED.concept, title = EXCLUDED.title, subtitle = EXCLUDED.subtitle,
            keywords = EXCLUDED.keywords, related = EXCLUDED.related,
            related_text = EXCLUDED.related_text, scope_resource = EXCLUDED.scope_resource,
            scope_action = EXCLUDED.scope_action, scope_attrs = EXCLUDED.scope_attrs,
            app = EXCLUDED.app, route = EXCLUDED.route, updated_at = EXCLUDED.updated_at
        "#,
    )
    .bind(topic)
    .bind(key)
    .bind(entry.concept)
    .bind(&entry.title)
    .bind(&entry.subtitle)
    .bind(&keywords)
    .bind(&entry.related)
    .bind(entry.scope.resource)
    .bind(entry.scope.action)
    .bind(serde_json::Value::Object(attrs))
    .bind(entry.app)
    .bind(&entry.route)
    .bind(entry.updated_at)
    .execute(conn(tx))
    .await
    .map_err(AppError::internal)?;
    rehash(tx, "e.topic = $1 AND e.id = $2", Some((topic, key))).await?;
    relate(tx, key).await
}

/// Entries naming `key` as related pick up its title as it now is, or lose it.
async fn relate(tx: &mut Tx, key: Uuid) -> AppResult<()> {
    sqlx::query!(
        r#"
        UPDATE search.entry e
        SET related_text = COALESCE((SELECT string_agg(r.title, ' ' ORDER BY r.title)
                                     FROM search.entry r WHERE r.id = ANY(e.related)), '')
        WHERE $1 = ANY(e.related)
        "#,
        key
    )
    .execute(conn(tx))
    .await
    .map_err(AppError::internal)?;
    sqlx::query(AssertSqlSafe(format!(
        "UPDATE search.entry e SET text_hash = encode(sha256(convert_to({EMBEDDED}, 'UTF8')), 'hex'), \
         embedding = NULL, model = NULL \
         WHERE $1 = ANY(e.related) AND text_hash <> encode(sha256(convert_to({EMBEDDED}, 'UTF8')), 'hex')"
    )))
    .bind(key)
    .execute(conn(tx))
    .await
    .map_err(AppError::internal)?;
    Ok(())
}

/// Drops the embedding of an entry whose text changed.
async fn rehash(tx: &mut Tx, which: &str, key: Option<(&str, Uuid)>) -> AppResult<()> {
    let mut query = sqlx::query(AssertSqlSafe(format!(
        "UPDATE search.entry e SET text_hash = encode(sha256(convert_to({EMBEDDED}, 'UTF8')), 'hex'), \
         embedding = NULL, model = NULL \
         WHERE {which} AND text_hash <> encode(sha256(convert_to({EMBEDDED}, 'UTF8')), 'hex')"
    )));
    if let Some((topic, id)) = key {
        query = query.bind(topic).bind(id);
    }
    query
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
    Ok(())
}

/// The org's hidden apps, whose entries no one finds (ADR 0052).
pub struct HiddenAppRows;

#[async_trait]
impl Project<AppVisibilityTopic> for HiddenAppRows {
    fn removes(&self, _event: &AppVisibilityEvent) -> bool {
        false
    }

    async fn put(&self, tx: &mut Tx, event: &TopicEnvelope<AppVisibilityTopic>) -> AppResult<()> {
        sqlx::query!(
            r#"
            INSERT INTO search.hidden_app (key, hidden) VALUES ($1, $2)
            ON CONFLICT (key) DO UPDATE SET hidden = EXCLUDED.hidden
            "#,
            event.key,
            &event.entity.hidden,
        )
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
        Ok(())
    }

    async fn remove(&self, tx: &mut Tx, key: &str) -> AppResult<()> {
        sqlx::query!("DELETE FROM search.hidden_app WHERE key = $1", key)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        Ok(())
    }
}

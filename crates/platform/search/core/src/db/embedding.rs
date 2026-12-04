use app_db::conn;
use app_embedder::Embedder;
use app_error::{AppError, AppResult};
use app_persistence::{RunScheduled, Schedule, Tx};
use async_trait::async_trait;
use chrono::{DateTime, Utc};
use std::fmt::Write;
use std::sync::Arc;

/// pgvector's text form, bound as `text` and cast, so sqlx needs no vector type.
pub struct Embedding;

impl Embedding {
    pub fn literal(v: &[f32]) -> String {
        let mut text = String::with_capacity(v.len() * 10 + 2);
        text.push('[');
        for (i, x) in v.iter().enumerate() {
            if i > 0 {
                text.push(',');
            }
            let _ = write!(text, "{x}");
        }
        text.push(']');
        text
    }
}

/// Every minute, embeds the entries whose text changed since they were last embedded, or were
/// embedded by another model (ADR 0058).
pub struct EmbedEntries;

impl Schedule for EmbedEntries {
    const NAME: &'static str = "search.embed_entries";
    const CRON: &'static str = "* * * * *";
}

const BATCH: i64 = 64;
/// A run's bound, so one slot never holds its transaction for long; the next takes the rest.
const BATCHES: usize = 16;

pub struct Embeds(pub Arc<dyn Embedder>);

#[async_trait]
impl RunScheduled<EmbedEntries> for Embeds {
    async fn run(&self, tx: &mut Tx, _slot: DateTime<Utc>) -> AppResult<()> {
        let model = self.0.model().to_owned();
        for _ in 0..BATCHES {
            let rows = sqlx::query!(
                r#"
                SELECT id, document AS "document!", text_hash AS "text_hash!" FROM search.entry
                WHERE embedded_hash IS NULL OR embedded_hash <> text_hash OR model IS DISTINCT FROM $1
                ORDER BY id LIMIT $2
                FOR UPDATE SKIP LOCKED
                "#,
                model,
                BATCH,
            )
            .fetch_all(conn(tx))
            .await
            .map_err(AppError::internal)?;
            if rows.is_empty() {
                break;
            }
            let embedder = self.0.clone();
            let texts: Vec<String> = rows.iter().map(|r| r.document.clone()).collect();
            let vectors = tokio::task::spawn_blocking(move || {
                let texts: Vec<&str> = texts.iter().map(String::as_str).collect();
                embedder.embed(&texts)
            })
            .await
            .map_err(AppError::internal)?
            .map_err(AppError::internal)?;
            let ids: Vec<String> = rows.iter().map(|r| r.id.clone()).collect();
            let hashes: Vec<String> = rows.iter().map(|r| r.text_hash.clone()).collect();
            let literals: Vec<String> = vectors.iter().map(|v| Embedding::literal(v)).collect();
            sqlx::query!(
                r#"
                UPDATE search.entry e SET embedding = b.v::vector, model = $4, embedded_hash = b.hash
                FROM unnest($1::text[], $2::text[], $3::text[]) AS b(id, hash, v)
                WHERE e.id = b.id
                "#,
                &ids,
                &hashes,
                &literals,
                model,
            )
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
            if (rows.len() as i64) < BATCH {
                break;
            }
        }
        Ok(())
    }
}

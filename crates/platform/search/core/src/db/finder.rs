use super::scope::push_visible;
use crate::application::{Finder, Found, Query};
use crate::db::Embedding;
use app_db::Generations;
use app_error::{AppError, AppResult};
use sqlx::{PgPool, Postgres, QueryBuilder};

/// Reciprocal rank fusion's constant (Cormack et al., 2009).
const RRF_K: i64 = 60;
/// How many nearest entries the vector ranking proposes.
const NEAREST: i64 = 50;
/// Farther than this, an entry means something else: `bge-small`'s cosine distances between
/// unrelated short texts sit above it.
const MAX_DISTANCE: f64 = 0.3;

pub struct PgFinder {
    pool: PgPool,
    generations: Generations<()>,
}

impl PgFinder {
    pub fn new(pool: PgPool, queues: &'static [&'static str]) -> Self {
        let generations = Generations::new(pool.clone()).then((), queues);
        Self { pool, generations }
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: String,
    concept: String,
    title: String,
    subtitle: Option<String>,
    app: String,
    route: String,
}

fn escape_like(text: &str) -> String {
    text.replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_")
}

/// One query: the candidates the trigram and full-text indexes (and the vector index, given an
/// embedding) find among what the caller may see; then exact and prefix matches on the title
/// first, then the fused rankings, then the most recent; at most `per_concept` of each concept.
pub fn build(query: &Query) -> QueryBuilder<Postgres> {
    let text = query.text.clone();
    let anywhere = format!("%{}%", escape_like(&text));
    let prefix = format!("{}%", escape_like(&text));
    let mut sql = QueryBuilder::new("WITH q AS (SELECT ");
    sql.push_bind(text.clone())
        .push("::text AS text, plainto_tsquery('english', ")
        .push_bind(text.clone())
        .push(") AS words");
    match &query.embedding {
        Some(v) => {
            sql.push(", ").push_bind(Embedding::literal(v)).push("::vector AS v");
        }
        None => {
            sql.push(", NULL::vector AS v");
        }
    }
    sql.push("), candidates AS (SELECT e.id FROM search.entry e, q WHERE (e.document LIKE ")
        .push_bind(anywhere.clone())
        .push(" OR q.text <% e.document OR e.words @@ q.words) AND ");
    push_visible(&mut sql, &query.visible);
    if query.embedding.is_some() {
        sql.push(" UNION SELECT id FROM (SELECT e.id FROM search.entry e, q WHERE e.embedding IS NOT NULL AND ");
        push_visible(&mut sql, &query.visible);
        sql.push(" ORDER BY e.embedding <=> q.v LIMIT ")
            .push_bind(NEAREST)
            .push(") nearest");
    }
    sql.push(
        "), scored AS (SELECT e.id, e.concept, e.title, e.subtitle, e.app, e.route, e.updated_at, \
         CASE WHEN lower(e.title) = q.text THEN 0 WHEN lower(e.title) LIKE ",
    )
    .push_bind(prefix)
    .push(
        " THEN 1 ELSE 2 END AS tier, \
         CASE WHEN e.document LIKE ",
    )
    .push_bind(anywhere)
    .push(
        " THEN 1.0 ELSE word_similarity(q.text, e.document) END AS trigram, \
         ts_rank_cd(e.words, q.words) AS full_text, \
         e.embedding <=> q.v AS distance \
         FROM search.entry e JOIN candidates c ON c.id = e.id, q), \
         matched AS (SELECT * FROM scored WHERE trigram >= 0.3 OR full_text > 0 OR distance < ",
    )
    .push_bind(MAX_DISTANCE)
    .push(
        "), fused AS (SELECT *, \
         CASE WHEN trigram >= 0.3 THEN 1.0 / (",
    )
    .push_bind(RRF_K)
    .push(" + rank() OVER (ORDER BY trigram DESC)) ELSE 0 END + CASE WHEN full_text > 0 THEN 1.0 / (")
    .push_bind(RRF_K)
    .push(" + rank() OVER (ORDER BY full_text DESC)) ELSE 0 END + CASE WHEN distance < ")
    .push_bind(MAX_DISTANCE)
    .push(" THEN 1.0 / (")
    .push_bind(RRF_K)
    .push(
        " + rank() OVER (ORDER BY distance)) ELSE 0 END AS score FROM matched), \
         ordered AS (SELECT *, row_number() OVER (ORDER BY tier, score DESC, updated_at DESC, id) AS position FROM fused), \
         capped AS (SELECT *, row_number() OVER (PARTITION BY concept ORDER BY position) AS nth FROM ordered) \
         SELECT id, concept, title, subtitle, app, route FROM capped WHERE nth <= ",
    )
    .push_bind(query.per_concept)
    .push(" ORDER BY position LIMIT ")
    .push_bind(query.limit);
    sql
}

#[async_trait::async_trait]
impl Finder for PgFinder {
    async fn find(&self, query: &Query) -> AppResult<Vec<Found>> {
        self.generations.serving().await?;
        let rows: Vec<Row> = build(query)
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;
        Ok(rows
            .into_iter()
            .map(|r| Found {
                id: r.id,
                concept: r.concept,
                title: r.title,
                subtitle: r.subtitle,
                app: r.app,
                route: r.route,
            })
            .collect())
    }
}

use super::scope::push_visible;
use crate::application::{Finder, Found, Query};
use crate::db::Embedding;
use app_db::Generations;
use app_error::{AppError, AppResult};
use sqlx::{PgPool, Postgres, QueryBuilder};

/// Reciprocal rank fusion's constant (Cormack et al., 2009).
const RRF_K: i64 = 60;
/// How many of the most recent entries each text index proposes: typeahead shows 20.
const PER_INDEX: i64 = 200;
/// Farther than this, an entry means something else. `bge-small`'s cosine distances are
/// compressed: a query by meaning sits about 0.34 from "Standup minutes" and 0.45 to 0.55 from
/// unrelated titles.
const MAX_DISTANCE: f64 = 0.4;
/// Only so many of the nearest within it count, so a vague query's meaning adds a few
/// entries, not a page of loosely related ones.
const NEAREST_COUNTED: i64 = 5;
/// Below this word similarity, spelling alone doesn't count as a match: a typo or two in a
/// short word stays above it.
const MIN_SIMILARITY: f64 = 0.3;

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
fn build(query: &Query) -> QueryBuilder<Postgres> {
    build_after("", query)
}

fn build_after(head: &str, query: &Query) -> QueryBuilder<Postgres> {
    let text = query.text.clone();
    let anywhere = format!("%{}%", escape_like(&text));
    let prefix = format!("{}%", escape_like(&text));
    let vector = query.embedding.as_deref().map(Embedding::literal);
    // Candidates by each index, with the query's values bound in place so the planner sees
    // them: the trigram index serves `LIKE` and `<%`, the full-text one `@@`, HNSW the nearest.
    let mut sql = QueryBuilder::new(head);
    // One branch per index, so each is an index scan rather than an `OR` the planner may
    // scan, each capped to its most recent matches. Spelling alone (`<%`, costly to recheck
    // on many rows) is asked only when too few entries hold the text as it was typed.
    sql.push("WITH literal AS (SELECT e.id FROM search.entry e WHERE e.document LIKE ");
    sql.push_bind(anywhere.clone()).push(" AND ");
    push_visible(&mut sql, &query.visible);
    sql.push(" ORDER BY e.updated_at DESC LIMIT ")
        .push_bind(PER_INDEX);
    sql.push("), candidates AS (SELECT id FROM literal UNION (SELECT e.id FROM search.entry e WHERE lower(e.title) LIKE ")
        .push_bind(prefix.clone())
        .push(" AND ");
    push_visible(&mut sql, &query.visible);
    sql.push(" ORDER BY e.updated_at DESC LIMIT ")
        .push_bind(PER_INDEX);
    sql.push(
        ") UNION (SELECT e.id FROM search.entry e WHERE e.words @@ plainto_tsquery('english', ",
    )
    .push_bind(text.clone())
    .push(") AND ");
    push_visible(&mut sql, &query.visible);
    sql.push(" ORDER BY e.updated_at DESC LIMIT ")
        .push_bind(PER_INDEX);
    sql.push(") UNION (SELECT e.id FROM search.entry e WHERE (SELECT count(*) FROM literal) < ")
        .push_bind(query.limit)
        .push(" AND ")
        .push_bind(text.clone())
        .push(" <% e.document AND ");
    push_visible(&mut sql, &query.visible);
    sql.push(" ORDER BY e.updated_at DESC LIMIT ")
        .push_bind(PER_INDEX)
        .push(")");
    if let Some(v) = &vector {
        sql.push(" UNION SELECT id FROM (SELECT e.id FROM search.entry e WHERE e.embedding IS NOT NULL AND ");
        push_visible(&mut sql, &query.visible);
        sql.push(" ORDER BY e.embedding <=> ")
            .push_bind(v.clone())
            .push("::vector LIMIT ")
            .push_bind(NEAREST_COUNTED)
            .push(") nearest");
    }
    sql.push(
        "), scored AS (SELECT e.id, e.concept, e.title, e.subtitle, e.app, e.route, e.updated_at, \
         CASE WHEN lower(e.title) = ",
    )
    .push_bind(text.clone())
    .push(" THEN 0 WHEN lower(e.title) LIKE ")
    .push_bind(prefix)
    .push(" THEN 1 ELSE 2 END AS tier, CASE WHEN e.document LIKE ")
    .push_bind(anywhere)
    .push(" THEN 1.0 ELSE word_similarity(")
    .push_bind(text.clone())
    .push(", e.document) END AS trigram, ts_rank_cd(e.words, plainto_tsquery('english', ")
    .push_bind(text)
    .push(")) AS full_text, ");
    match &vector {
        Some(v) => {
            sql.push("e.embedding <=> ")
                .push_bind(v.clone())
                .push("::vector");
        }
        None => {
            sql.push("NULL::float8");
        }
    }
    sql.push(
        " AS distance FROM search.entry e JOIN candidates c ON c.id = e.id), \
         matched AS (SELECT * FROM scored WHERE trigram >= ",
    )
    .push_bind(MIN_SIMILARITY)
    .push(" OR full_text > 0 OR distance < ")
    .push_bind(MAX_DISTANCE)
    .push("), fused AS (SELECT *, CASE WHEN trigram >= ")
    .push_bind(MIN_SIMILARITY)
    .push(" THEN 1.0 / (")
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

/// `<%` matches above `pg_trgm.word_similarity_threshold`, 0.6 by default, which a typo in a
/// short word falls below: lowered to [`MIN_SIMILARITY`] for this query's transaction only.
async fn tolerate_typos(tx: &mut sqlx::Transaction<'_, Postgres>) -> AppResult<()> {
    sqlx::query("SELECT set_config('pg_trgm.word_similarity_threshold', $1, true)")
        .bind(MIN_SIMILARITY.to_string())
        .execute(&mut **tx)
        .await
        .map_err(AppError::internal)?;
    Ok(())
}

#[async_trait::async_trait]
impl Finder for PgFinder {
    async fn find(&self, query: &Query) -> AppResult<Vec<Found>> {
        self.generations.serving().await?;
        let mut tx = self.pool.begin().await.map_err(AppError::internal)?;
        tolerate_typos(&mut tx).await?;
        let rows: Vec<Row> = build(query)
            .build_query_as()
            .fetch_all(&mut *tx)
            .await
            .map_err(AppError::internal)?;
        tx.commit().await.map_err(AppError::internal)?;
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

/// `EXPLAIN` of the query for `text`, as a caller who may see every entry of `resources`
/// (`(resource, action)`) asks it, with no embedding: for the tests asserting its indexes.
pub async fn explain(
    pool: &PgPool,
    text: &str,
    resources: &[(&'static str, &'static str)],
) -> AppResult<String> {
    let query = Query {
        text: text.to_lowercase(),
        visible: resources
            .iter()
            .map(|&(resource, action)| crate::application::Visible {
                resource,
                action,
                filter: app_authz::Filter::True,
            })
            .collect(),
        embedding: None,
        per_concept: 5,
        limit: 20,
    };
    let mut tx = pool.begin().await.map_err(AppError::internal)?;
    tolerate_typos(&mut tx).await?;
    let lines: Vec<String> = build_after("EXPLAIN ", &query)
        .build_query_scalar()
        .fetch_all(&mut *tx)
        .await
        .map_err(AppError::internal)?;
    Ok(lines.join("\n"))
}

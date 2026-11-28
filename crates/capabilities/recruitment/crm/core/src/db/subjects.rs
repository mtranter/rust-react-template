use crate::application::{Listed, PageRequest, SubjectMatch, Subjects, Tx};
use crate::domain::SubjectKind;
use app_db::{Generations, Project, conn};
use app_error::{AppError, AppResult};
use app_events::TopicEnvelope;
use async_trait::async_trait;
use candidates_api::events::v1::{CandidateEvent, CandidateTopic};
use clients_api::events::v1::{ClientEvent, ClientTopic};
use sqlx::{PgPool, QueryBuilder};
use uuid::Uuid;

/// The queues feeding the first generation of the copy: renaming one strands
/// it, so a new shape is a new generation (`_v2` queues and tables).
pub const COPY_CANDIDATES: &str = "crm.copy_candidates";
pub const COPY_CLIENTS: &str = "crm.copy_clients";

fn id(key: &str) -> AppResult<Uuid> {
    Uuid::parse_str(key).map_err(AppError::internal)
}

pub struct CandidateRows;

#[async_trait]
impl Project<CandidateTopic> for CandidateRows {
    fn removes(&self, _event: &CandidateEvent) -> bool {
        false
    }

    async fn put(&self, tx: &mut Tx, event: &TopicEnvelope<CandidateTopic>) -> AppResult<()> {
        sqlx::query!(
            r#"
            INSERT INTO crm.candidate (id, name) VALUES ($1, $2)
            ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name
            "#,
            event.entity.id,
            event.entity.name,
        )
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
        Ok(())
    }

    async fn remove(&self, tx: &mut Tx, key: &str) -> AppResult<()> {
        sqlx::query!("DELETE FROM crm.candidate WHERE id = $1", id(key)?)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        Ok(())
    }
}

/// A client's row and its contacts' rows, rewritten together.
pub struct ClientRows;

#[async_trait]
impl Project<ClientTopic> for ClientRows {
    fn removes(&self, _event: &ClientEvent) -> bool {
        false
    }

    async fn put(&self, tx: &mut Tx, event: &TopicEnvelope<ClientTopic>) -> AppResult<()> {
        let client = &event.entity;
        sqlx::query!(
            r#"
            INSERT INTO crm.client (id, name) VALUES ($1, $2)
            ON CONFLICT (id) DO UPDATE SET name = EXCLUDED.name
            "#,
            client.id,
            client.name,
        )
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
        sqlx::query!("DELETE FROM crm.contact WHERE client_id = $1", client.id)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        for contact in &client.contacts {
            sqlx::query!(
                r#"
                INSERT INTO crm.contact (id, client_id, name, title) VALUES ($1, $2, $3, $4)
                ON CONFLICT (id) DO UPDATE
                SET client_id = EXCLUDED.client_id, name = EXCLUDED.name, title = EXCLUDED.title
                "#,
                contact.id,
                client.id,
                contact.name,
                contact.title,
            )
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        }
        Ok(())
    }

    async fn remove(&self, tx: &mut Tx, key: &str) -> AppResult<()> {
        let client = id(key)?;
        sqlx::query!("DELETE FROM crm.contact WHERE client_id = $1", client)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        sqlx::query!("DELETE FROM crm.client WHERE id = $1", client)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        Ok(())
    }
}

/// Finds subjects in the copy, once it has caught up (ADR 0036).
pub struct PgSubjects {
    pool: PgPool,
    generations: Generations<()>,
}

impl PgSubjects {
    pub fn new(pool: PgPool) -> Self {
        let generations = Generations::new(pool.clone()).then((), &[COPY_CANDIDATES, COPY_CLIENTS]);
        Self { pool, generations }
    }
}

#[derive(sqlx::FromRow)]
struct MatchRow {
    kind: String,
    id: Uuid,
    name: String,
    client_id: Option<Uuid>,
    client_name: Option<String>,
}

fn starts_with(name: &str) -> String {
    let escaped = name
        .to_lowercase()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("{escaped}%")
}

const UNION: &str = "( \
    SELECT 'candidate' AS kind, id, name, NULL::uuid AS client_id, NULL::text AS client_name \
        FROM crm.candidate \
    UNION ALL SELECT 'client', id, name, NULL::uuid, NULL::text FROM crm.client \
    UNION ALL SELECT 'contact', c.id, c.name, c.client_id, cl.name \
        FROM crm.contact c LEFT JOIN crm.client cl ON cl.id = c.client_id \
    ) s";

fn push_matching(sql: &mut QueryBuilder<sqlx::Postgres>, name: &str, kind: Option<SubjectKind>) {
    sql.push(" WHERE lower(s.name) LIKE ")
        .push_bind(starts_with(name));
    if let Some(kind) = kind {
        sql.push(" AND s.kind = ").push_bind(kind.as_str());
    }
}

#[async_trait]
impl Subjects for PgSubjects {
    async fn search(
        &self,
        name: &str,
        kind: Option<SubjectKind>,
        page: PageRequest,
    ) -> AppResult<Listed<SubjectMatch>> {
        self.generations.serving().await?;
        let mut sql = QueryBuilder::new(format!(
            "SELECT s.kind, s.id, s.name, s.client_id, s.client_name FROM {UNION}"
        ));
        push_matching(&mut sql, name, kind);
        sql.push(" ORDER BY lower(s.name), s.id LIMIT ")
            .push_bind(page.limit)
            .push(" OFFSET ")
            .push_bind(page.offset);
        let rows: Vec<MatchRow> = sql
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;
        let mut count = QueryBuilder::new(format!("SELECT COUNT(*) FROM {UNION}"));
        push_matching(&mut count, name, kind);
        let total: i64 = count
            .build_query_scalar()
            .fetch_one(&self.pool)
            .await
            .map_err(AppError::internal)?;
        Ok(Listed {
            items: rows
                .into_iter()
                .map(|r| SubjectMatch {
                    kind: SubjectKind::parse(&r.kind).expect("the union names only known kinds"),
                    id: r.id,
                    name: r.name,
                    client_id: r.client_id,
                    client_name: r.client_name,
                })
                .collect(),
            total: Some(total),
        })
    }
}

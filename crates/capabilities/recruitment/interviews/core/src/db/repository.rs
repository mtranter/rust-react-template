use crate::application::{
    ApplicationRef, Expected, InterviewFilter, InterviewListing, InterviewRepository,
    InterviewSortKey, ListQuery, Listed, Tx, Version, Versioned,
};
use crate::db::copies::{COPY_APPLICATIONS, COPY_CANDIDATES, COPY_JOBS};
use crate::domain::{
    Interview, InterviewId, InterviewKind, InterviewOutcome, InterviewStatus, Slot, Stored,
};
use app_authz::Rows;
use app_db::{Clause, Column, Columns, Generations, conn, push_list_clauses, push_scope};
use app_error::{AppError, AppResult};
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

/// The copies' tables, one generation of each, served together.
#[derive(Debug, Clone, Copy)]
struct Copies {
    applications: &'static str,
    candidates: &'static str,
    jobs: &'static str,
}

pub struct PgInterviewRepository {
    pool: PgPool,
    copies: Generations<Copies>,
}

impl PgInterviewRepository {
    pub fn new(pool: PgPool) -> Self {
        // A rebuilt copy goes first, with its own queue, until the old one retires.
        let copies = Generations::new(pool.clone()).then(
            Copies {
                applications: "interviews.application",
                candidates: "interviews.candidate",
                jobs: "interviews.job",
            },
            &[COPY_APPLICATIONS, COPY_CANDIDATES, COPY_JOBS],
        );
        Self { pool, copies }
    }
}

fn sort_column(key: InterviewSortKey) -> &'static str {
    match key {
        InterviewSortKey::ScheduledAt => "i.scheduled_at",
        InterviewSortKey::CandidateName => "lower(c.name)",
        InterviewSortKey::JobTitle => "lower(j.title)",
        InterviewSortKey::Status => "i.status",
        InterviewSortKey::CreatedAt => "i.created_at",
    }
}

/// Where an interview's attributes are, for a plan's filter to become a list's
/// `WHERE` (ADR 0040). Lists alias `interviews.interview` as `i`.
pub struct InterviewColumns;

impl Columns for InterviewColumns {
    type Resource = Interview;

    fn column(attr: &str) -> Option<Column> {
        match attr {
            "id" => Some(Column::uuid("i.id")),
            "applicationId" => Some(Column::uuid("i.application_id")),
            "status" => Some(Column::text("i.status")),
            _ => None,
        }
    }
}

const COLUMNS: &str = "i.id, i.application_id, i.kind, i.scheduled_at, i.duration_minutes, \
                       i.interviewers, i.location, i.status, i.outcome, i.feedback, \
                       i.created_at, i.version";

fn corrupt(what: &str, raw: &str) -> AppError {
    AppError::internal(std::io::Error::other(format!("unknown {what} {raw}")))
}

#[derive(sqlx::FromRow)]
struct InterviewRow {
    id: Uuid,
    application_id: Uuid,
    kind: String,
    scheduled_at: DateTime<Utc>,
    duration_minutes: i32,
    interviewers: Vec<String>,
    location: String,
    status: String,
    outcome: Option<String>,
    feedback: String,
    created_at: DateTime<Utc>,
    version: i64,
}

impl InterviewRow {
    fn restore(self) -> AppResult<Versioned<Interview>> {
        let kind = InterviewKind::parse(&self.kind).ok_or_else(|| corrupt("kind", &self.kind))?;
        let status =
            InterviewStatus::parse(&self.status).ok_or_else(|| corrupt("status", &self.status))?;
        let outcome = self
            .outcome
            .map(|o| InterviewOutcome::parse(&o).ok_or_else(|| corrupt("outcome", &o)))
            .transpose()?;
        Ok(Versioned {
            entity: Interview::restore(Stored {
                id: self.id.into(),
                application_id: self.application_id,
                slot: Slot {
                    kind,
                    scheduled_at: self.scheduled_at,
                    duration_minutes: self.duration_minutes,
                    interviewers: self.interviewers,
                    location: self.location,
                },
                status,
                outcome,
                feedback: self.feedback,
                created_at: self.created_at,
            }),
            version: Version::from_i64(self.version),
        })
    }
}

#[derive(sqlx::FromRow)]
struct ListingRow {
    #[sqlx(flatten)]
    interview: InterviewRow,
    candidate_id: Option<Uuid>,
    job_id: Option<Uuid>,
    candidate_name: Option<String>,
    job_title: Option<String>,
}

fn push_from(
    sql: &mut QueryBuilder<Postgres>,
    copies: Copies,
    filter: &InterviewFilter,
    rows: &Rows,
) {
    sql.push(format_args!(
        " FROM interviews.interview i \
         LEFT JOIN {} a ON a.id = i.application_id \
         LEFT JOIN {} c ON c.id = a.candidate_id \
         LEFT JOIN {} j ON j.id = a.job_id WHERE TRUE",
        copies.applications, copies.candidates, copies.jobs
    ));
    push_scope::<InterviewColumns>(sql, Clause::And, rows);
    if let Some(id) = filter.application_id {
        sql.push(" AND i.application_id = ").push_bind(id);
    }
    if let Some(id) = filter.candidate_id {
        sql.push(" AND a.candidate_id = ").push_bind(id);
    }
    if let Some(id) = filter.job_id {
        sql.push(" AND a.job_id = ").push_bind(id);
    }
    if let Some(status) = filter.status {
        sql.push(" AND i.status = ").push_bind(status.as_str());
    }
    if let Some(from) = filter.from {
        sql.push(" AND i.scheduled_at >= ").push_bind(from);
    }
    if let Some(to) = filter.to {
        sql.push(" AND i.scheduled_at < ").push_bind(to);
    }
}

#[async_trait::async_trait]
impl InterviewRepository for PgInterviewRepository {
    async fn get(&self, id: InterviewId) -> AppResult<Option<Versioned<Interview>>> {
        let mut sql = QueryBuilder::new(format!(
            "SELECT {COLUMNS} FROM interviews.interview i WHERE i.id = "
        ));
        sql.push_bind(id.as_uuid());
        let row: Option<InterviewRow> = sql
            .build_query_as()
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::internal)?;
        row.map(InterviewRow::restore).transpose()
    }

    async fn list(
        &self,
        query: &ListQuery<InterviewSortKey>,
        filter: &InterviewFilter,
        rows: &Rows,
    ) -> AppResult<Listed<InterviewListing>> {
        let copies = self.copies.serving().await?;
        let mut sql = QueryBuilder::new(format!(
            "SELECT {COLUMNS}, a.candidate_id, a.job_id, c.name AS candidate_name, \
             j.title AS job_title"
        ));
        push_from(&mut sql, copies, filter, rows);
        push_list_clauses(&mut sql, query, sort_column, "i.scheduled_at, i.id");
        let found: Vec<ListingRow> = sql
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;

        let total = match query.page {
            Some(_) => {
                let mut count = QueryBuilder::new("SELECT COUNT(*)");
                push_from(&mut count, copies, filter, rows);
                Some(
                    count
                        .build_query_scalar()
                        .fetch_one(&self.pool)
                        .await
                        .map_err(AppError::internal)?,
                )
            }
            None => None,
        };

        let items = found
            .into_iter()
            .map(|r| {
                Ok(InterviewListing {
                    interview: r.interview.restore()?,
                    candidate_id: r.candidate_id,
                    job_id: r.job_id,
                    candidate_name: r.candidate_name,
                    job_title: r.job_title,
                })
            })
            .collect::<AppResult<_>>()?;
        Ok(Listed { items, total })
    }

    async fn application(&self, id: Uuid) -> AppResult<Option<ApplicationRef>> {
        let copies = self.copies.serving().await?;
        #[derive(sqlx::FromRow)]
        struct Row {
            candidate_id: Uuid,
            job_id: Uuid,
            stage: String,
            candidate_name: Option<String>,
            job_title: Option<String>,
        }
        let mut sql = QueryBuilder::new(format!(
            "SELECT a.candidate_id, a.job_id, a.stage, c.name AS candidate_name, \
             j.title AS job_title FROM {} a \
             LEFT JOIN {} c ON c.id = a.candidate_id \
             LEFT JOIN {} j ON j.id = a.job_id WHERE a.id = ",
            copies.applications, copies.candidates, copies.jobs
        ));
        sql.push_bind(id);
        let row: Option<Row> = sql
            .build_query_as()
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::internal)?;
        Ok(row.map(|r| ApplicationRef {
            candidate_id: r.candidate_id,
            job_id: r.job_id,
            stage: r.stage,
            candidate_name: r.candidate_name,
            job_title: r.job_title,
        }))
    }

    async fn save(
        &self,
        tx: &mut Tx,
        interview: &Interview,
        expected: Expected,
    ) -> AppResult<Version> {
        let slot = interview.slot();
        let outcome = interview.outcome().map(InterviewOutcome::as_str);
        match expected {
            // A duplicate id is an internal error: ids are minted, not client-chosen.
            Expected::New => {
                let version = sqlx::query_scalar!(
                    r#"
                    INSERT INTO interviews.interview (id, application_id, kind, scheduled_at,
                        duration_minutes, interviewers, location, status, outcome, feedback,
                        created_at, version)
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 1)
                    RETURNING version
                    "#,
                    interview.id().as_uuid(),
                    interview.application_id(),
                    slot.kind.as_str(),
                    slot.scheduled_at,
                    slot.duration_minutes,
                    &slot.interviewers,
                    slot.location,
                    interview.status().as_str(),
                    outcome,
                    interview.feedback(),
                    interview.created_at(),
                )
                .fetch_one(conn(tx))
                .await
                .map_err(AppError::internal)?;
                Ok(Version::from_i64(version))
            }
            // No row updated ⇒ the interview changed since the caller read it.
            Expected::Version(expected) => {
                let updated = sqlx::query_scalar!(
                    r#"
                    UPDATE interviews.interview
                    SET kind = $2, scheduled_at = $3, duration_minutes = $4, interviewers = $5,
                        location = $6, status = $7, outcome = $8, feedback = $9,
                        version = version + 1
                    WHERE id = $1 AND version = $10
                    RETURNING version
                    "#,
                    interview.id().as_uuid(),
                    slot.kind.as_str(),
                    slot.scheduled_at,
                    slot.duration_minutes,
                    &slot.interviewers,
                    slot.location,
                    interview.status().as_str(),
                    outcome,
                    interview.feedback(),
                    expected.as_i64(),
                )
                .fetch_optional(conn(tx))
                .await
                .map_err(AppError::internal)?;

                updated.map(Version::from_i64).ok_or_else(|| {
                    AppError::precondition_failed("the interview was modified by someone else")
                })
            }
        }
    }
}

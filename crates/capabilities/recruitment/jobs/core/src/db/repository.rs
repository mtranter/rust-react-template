use crate::application::{
    Expected, JobFilter, JobListing, JobRepository, JobSortKey, ListQuery, Listed, Tx, Version,
    Versioned,
};
use crate::db::COPY_CLIENTS;
use crate::domain::{Job, JobDetails, JobId, JobStatus, Workplace};
use app_authz::Rows;
use app_db::{Clause, Column, Columns, Generations, conn, push_list_clauses, push_scope};
use app_error::{AppError, AppResult};
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, QueryBuilder};
use std::collections::HashMap;
use uuid::Uuid;

pub struct PgJobRepository {
    pool: PgPool,
    client_copy: Generations<&'static str>,
}

impl PgJobRepository {
    pub fn new(pool: PgPool) -> Self {
        // A rebuilt copy goes first, with its own queue, until the old one retires.
        let client_copy = Generations::new(pool.clone()).then("jobs.client", &[COPY_CLIENTS]);
        Self { pool, client_copy }
    }
}

fn sort_column(key: JobSortKey) -> &'static str {
    match key {
        JobSortKey::Title => "lower(j.title)",
        JobSortKey::ClientName => "lower(c.name)",
        JobSortKey::Status => "j.status",
        JobSortKey::CreatedAt => "j.created_at",
    }
}

/// Where a job's attributes are, for a plan's filter to become a list's `WHERE`
/// (ADR 0040). Lists alias `jobs.job` as `j`.
pub struct JobColumns;

impl Columns for JobColumns {
    type Resource = Job;

    fn column(attr: &str) -> Option<Column> {
        match attr {
            "id" => Some(Column::uuid("j.id")),
            "clientId" => Some(Column::uuid("j.client_id")),
            "status" => Some(Column::text("j.status")),
            _ => None,
        }
    }
}

const COLUMNS: &str = "j.id, j.client_id, j.title, j.description, j.required_skills, \
                       j.salary_min, j.salary_max, j.location, j.workplace, j.status, \
                       j.created_at, j.version";

#[derive(sqlx::FromRow)]
struct JobRow {
    id: Uuid,
    client_id: Uuid,
    title: String,
    description: String,
    required_skills: Vec<String>,
    salary_min: Option<i64>,
    salary_max: Option<i64>,
    location: String,
    workplace: String,
    status: String,
    created_at: DateTime<Utc>,
    version: i64,
}

impl JobRow {
    fn restore(self) -> AppResult<Versioned<Job>> {
        let workplace = Workplace::parse(&self.workplace).ok_or_else(|| {
            AppError::internal(std::io::Error::other(format!(
                "unknown workplace {}",
                self.workplace
            )))
        })?;
        let status = JobStatus::parse(&self.status).ok_or_else(|| {
            AppError::internal(std::io::Error::other(format!(
                "unknown job status {}",
                self.status
            )))
        })?;
        Ok(Versioned {
            entity: Job::restore(
                self.id.into(),
                JobDetails {
                    client_id: self.client_id,
                    title: self.title,
                    description: self.description,
                    required_skills: self.required_skills,
                    salary_min: self.salary_min,
                    salary_max: self.salary_max,
                    location: self.location,
                    workplace,
                    status,
                },
                self.created_at,
            ),
            version: Version::from_i64(self.version),
        })
    }
}

#[derive(sqlx::FromRow)]
struct ListingRow {
    #[sqlx(flatten)]
    job: JobRow,
    client_name: Option<String>,
}

fn push_from(sql: &mut QueryBuilder<Postgres>, clients: &str, filter: &JobFilter, rows: &Rows) {
    sql.push(format_args!(
        " FROM jobs.job j LEFT JOIN {clients} c ON c.id = j.client_id WHERE TRUE"
    ));
    push_scope::<JobColumns>(sql, Clause::And, rows);
    if let Some(client_id) = filter.client_id {
        sql.push(" AND j.client_id = ").push_bind(client_id);
    }
    if let Some(status) = filter.status {
        sql.push(" AND j.status = ").push_bind(status.as_str());
    }
    if let Some(skill) = filter
        .skill
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        sql.push(" AND EXISTS (SELECT 1 FROM unnest(j.required_skills) s WHERE lower(s) = lower(")
            .push_bind(skill.to_string())
            .push("))");
    }
}

#[async_trait::async_trait]
impl JobRepository for PgJobRepository {
    async fn get(&self, id: JobId) -> AppResult<Option<Versioned<Job>>> {
        let mut sql = QueryBuilder::new(format!("SELECT {COLUMNS} FROM jobs.job j WHERE j.id = "));
        sql.push_bind(id.as_uuid());
        let row: Option<JobRow> = sql
            .build_query_as()
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::internal)?;
        row.map(JobRow::restore).transpose()
    }

    async fn list(
        &self,
        query: &ListQuery<JobSortKey>,
        filter: &JobFilter,
        rows: &Rows,
    ) -> AppResult<Listed<JobListing>> {
        let clients = self.client_copy.serving().await?;
        let mut sql = QueryBuilder::new(format!("SELECT {COLUMNS}, c.name AS client_name"));
        push_from(&mut sql, clients, filter, rows);
        push_list_clauses(&mut sql, query, sort_column, "j.created_at DESC, j.id");
        let found: Vec<ListingRow> = sql
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;

        let total = match query.page {
            Some(_) => {
                let mut count = QueryBuilder::new("SELECT COUNT(*)");
                push_from(&mut count, clients, filter, rows);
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
                Ok(JobListing {
                    job: r.job.restore()?,
                    client_name: r.client_name,
                })
            })
            .collect::<AppResult<_>>()?;
        Ok(Listed { items, total })
    }

    async fn client_name(&self, client_id: Uuid) -> AppResult<Option<String>> {
        sqlx::query_scalar!("SELECT name FROM jobs.client WHERE id = $1", client_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::internal)
    }

    async fn titles(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        let rows = sqlx::query!("SELECT id, title FROM jobs.job WHERE id = ANY($1)", ids)
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;
        Ok(rows.into_iter().map(|r| (r.id, r.title)).collect())
    }

    async fn save(&self, tx: &mut Tx, job: &Job, expected: Expected) -> AppResult<Version> {
        match expected {
            // A duplicate id is an internal error: ids are minted, not client-chosen.
            Expected::New => {
                let version = sqlx::query_scalar!(
                    r#"
                    INSERT INTO jobs.job (id, client_id, title, description, required_skills,
                                          salary_min, salary_max, location, workplace, status,
                                          created_at, version)
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 1)
                    RETURNING version
                    "#,
                    job.id().as_uuid(),
                    job.client_id(),
                    job.title(),
                    job.description(),
                    job.required_skills(),
                    job.salary_min(),
                    job.salary_max(),
                    job.location(),
                    job.workplace().as_str(),
                    job.status().as_str(),
                    job.created_at(),
                )
                .fetch_one(conn(tx))
                .await
                .map_err(AppError::internal)?;
                Ok(Version::from_i64(version))
            }
            // No row updated ⇒ the job changed since the caller read it.
            Expected::Version(expected) => {
                let updated = sqlx::query_scalar!(
                    r#"
                    UPDATE jobs.job
                    SET client_id = $2, title = $3, description = $4, required_skills = $5,
                        salary_min = $6, salary_max = $7, location = $8, workplace = $9,
                        status = $10, version = version + 1
                    WHERE id = $1 AND version = $11
                    RETURNING version
                    "#,
                    job.id().as_uuid(),
                    job.client_id(),
                    job.title(),
                    job.description(),
                    job.required_skills(),
                    job.salary_min(),
                    job.salary_max(),
                    job.location(),
                    job.workplace().as_str(),
                    job.status().as_str(),
                    expected.as_i64(),
                )
                .fetch_optional(conn(tx))
                .await
                .map_err(AppError::internal)?;

                updated.map(Version::from_i64).ok_or_else(|| {
                    AppError::precondition_failed("the job was modified by someone else")
                })
            }
        }
    }
}

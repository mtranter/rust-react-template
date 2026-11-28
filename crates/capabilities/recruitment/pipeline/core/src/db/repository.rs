use crate::application::{
    ApplicationFilter, ApplicationListing, ApplicationRepository, ApplicationSortKey, Expected,
    ListQuery, Listed, Tx, Version, Versioned,
};
use crate::db::{COPY_CANDIDATES, COPY_JOBS};
use crate::domain::{Application, ApplicationId, Stage};
use app_authz::Rows;
use app_db::{
    Clause, Column, Columns, Generations, conn, map_db_error, push_list_clauses, push_scope,
};
use app_error::{AppError, AppResult};
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

#[derive(Clone, Copy)]
struct Copies {
    candidates: &'static str,
    jobs: &'static str,
}

pub struct PgApplicationRepository {
    pool: PgPool,
    copies: Generations<Copies>,
}

impl PgApplicationRepository {
    pub fn new(pool: PgPool) -> Self {
        // A rebuilt copy goes first, with its own queues, until the old one retires.
        let copies = Generations::new(pool.clone()).then(
            Copies {
                candidates: "pipeline.candidate",
                jobs: "pipeline.job",
            },
            &[COPY_CANDIDATES, COPY_JOBS],
        );
        Self { pool, copies }
    }
}

fn map_sqlx(err: sqlx::Error) -> AppError {
    map_db_error(err, |constraint| match constraint {
        "application_candidate_job_key" => Some(AppError::conflict(
            "this candidate already has an application for this job",
        )),
        _ => None,
    })
}

fn sort_column(key: ApplicationSortKey) -> &'static str {
    match key {
        ApplicationSortKey::CandidateName => "lower(c.name)",
        ApplicationSortKey::JobTitle => "lower(j.title)",
        ApplicationSortKey::Stage => "a.stage",
        ApplicationSortKey::StageChangedAt => "a.stage_changed_at",
        ApplicationSortKey::CreatedAt => "a.created_at",
    }
}

/// Where an application's attributes are, for a plan's filter to become a
/// list's `WHERE` (ADR 0040). Lists alias `pipeline.application` as `a`.
pub struct ApplicationColumns;

impl Columns for ApplicationColumns {
    type Resource = Application;

    fn column(attr: &str) -> Option<Column> {
        match attr {
            "id" => Some(Column::uuid("a.id")),
            "candidateId" => Some(Column::uuid("a.candidate_id")),
            "jobId" => Some(Column::uuid("a.job_id")),
            "stage" => Some(Column::text("a.stage")),
            _ => None,
        }
    }
}

const COLUMNS: &str = "a.id, a.candidate_id, a.job_id, a.stage, a.salary, a.created_at, \
                       a.stage_changed_at, a.version";

#[derive(sqlx::FromRow)]
struct ApplicationRow {
    id: Uuid,
    candidate_id: Uuid,
    job_id: Uuid,
    stage: String,
    salary: Option<i64>,
    created_at: DateTime<Utc>,
    stage_changed_at: DateTime<Utc>,
    version: i64,
}

impl ApplicationRow {
    fn restore(self) -> AppResult<Versioned<Application>> {
        let stage = Stage::parse(&self.stage).ok_or_else(|| {
            AppError::internal(std::io::Error::other(format!(
                "unknown stage {}",
                self.stage
            )))
        })?;
        Ok(Versioned {
            entity: Application::restore(
                self.id.into(),
                self.candidate_id,
                self.job_id,
                stage,
                self.salary,
                self.created_at,
                self.stage_changed_at,
            ),
            version: Version::from_i64(self.version),
        })
    }
}

#[derive(sqlx::FromRow)]
struct ListingRow {
    #[sqlx(flatten)]
    application: ApplicationRow,
    candidate_name: Option<String>,
    job_title: Option<String>,
}

fn push_from(
    sql: &mut QueryBuilder<Postgres>,
    copies: Copies,
    filter: &ApplicationFilter,
    rows: &Rows,
) {
    sql.push(format_args!(
        " FROM pipeline.application a \
         LEFT JOIN {} c ON c.id = a.candidate_id \
         LEFT JOIN {} j ON j.id = a.job_id WHERE TRUE",
        copies.candidates, copies.jobs
    ));
    push_scope::<ApplicationColumns>(sql, Clause::And, rows);
    if let Some(job_id) = filter.job_id {
        sql.push(" AND a.job_id = ").push_bind(job_id);
    }
    if let Some(candidate_id) = filter.candidate_id {
        sql.push(" AND a.candidate_id = ").push_bind(candidate_id);
    }
    if let Some(stage) = filter.stage {
        sql.push(" AND a.stage = ").push_bind(stage.as_str());
    }
}

#[async_trait::async_trait]
impl ApplicationRepository for PgApplicationRepository {
    async fn get(&self, id: ApplicationId) -> AppResult<Option<Versioned<Application>>> {
        let mut sql = QueryBuilder::new(format!(
            "SELECT {COLUMNS} FROM pipeline.application a WHERE a.id = "
        ));
        sql.push_bind(id.as_uuid());
        let row: Option<ApplicationRow> = sql
            .build_query_as()
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::internal)?;
        row.map(ApplicationRow::restore).transpose()
    }

    async fn list(
        &self,
        query: &ListQuery<ApplicationSortKey>,
        filter: &ApplicationFilter,
        rows: &Rows,
    ) -> AppResult<Listed<ApplicationListing>> {
        let copies = self.copies.serving().await?;
        let mut sql = QueryBuilder::new(format!(
            "SELECT {COLUMNS}, c.name AS candidate_name, j.title AS job_title"
        ));
        push_from(&mut sql, copies, filter, rows);
        push_list_clauses(&mut sql, query, sort_column, "a.created_at DESC, a.id");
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
                Ok(ApplicationListing {
                    application: r.application.restore()?,
                    candidate_name: r.candidate_name,
                    job_title: r.job_title,
                })
            })
            .collect::<AppResult<_>>()?;
        Ok(Listed { items, total })
    }

    async fn names(
        &self,
        candidate_id: Uuid,
        job_id: Uuid,
    ) -> AppResult<(Option<String>, Option<String>)> {
        let candidate_name = sqlx::query_scalar!(
            "SELECT name FROM pipeline.candidate WHERE id = $1",
            candidate_id
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::internal)?;
        let job_title = sqlx::query_scalar!("SELECT title FROM pipeline.job WHERE id = $1", job_id)
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::internal)?;
        Ok((candidate_name, job_title))
    }

    async fn save(
        &self,
        tx: &mut Tx,
        application: &Application,
        expected: Expected,
    ) -> AppResult<Version> {
        match expected {
            Expected::New => {
                let version = sqlx::query_scalar!(
                    r#"
                    INSERT INTO pipeline.application
                        (id, candidate_id, job_id, stage, salary, created_at, stage_changed_at, version)
                    VALUES ($1, $2, $3, $4, $5, $6, $7, 1)
                    RETURNING version
                    "#,
                    application.id().as_uuid(),
                    application.candidate_id(),
                    application.job_id(),
                    application.stage().as_str(),
                    application.salary(),
                    application.created_at(),
                    application.stage_changed_at(),
                )
                .fetch_one(conn(tx))
                .await
                .map_err(map_sqlx)?;
                Ok(Version::from_i64(version))
            }
            // No row updated ⇒ the application changed since the caller read it.
            Expected::Version(expected) => {
                let updated = sqlx::query_scalar!(
                    r#"
                    UPDATE pipeline.application
                    SET stage = $2, salary = $3, stage_changed_at = $4, version = version + 1
                    WHERE id = $1 AND version = $5
                    RETURNING version
                    "#,
                    application.id().as_uuid(),
                    application.stage().as_str(),
                    application.salary(),
                    application.stage_changed_at(),
                    expected.as_i64(),
                )
                .fetch_optional(conn(tx))
                .await
                .map_err(AppError::internal)?;

                updated.map(Version::from_i64).ok_or_else(|| {
                    AppError::precondition_failed("the application was modified by someone else")
                })
            }
        }
    }
}

use crate::application::{
    CandidateFilter, CandidateRepository, CandidateSortKey, Expected, ListQuery, Listed, Tx,
    Version, Versioned,
};
use crate::domain::{Candidate, CandidateId, CandidateProfile};
use app_authz::Rows;
use app_db::{Clause, Column, Columns, conn, push_list_clauses, push_scope};
use app_error::{AppError, AppResult};
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, QueryBuilder};
use std::collections::HashMap;
use std::str::FromStr;
use uuid::Uuid;

pub struct PgCandidateRepository {
    pool: PgPool,
}

impl PgCandidateRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn sort_column(key: CandidateSortKey) -> &'static str {
    match key {
        CandidateSortKey::Name => "lower(name)",
        CandidateSortKey::CreatedAt => "created_at",
        CandidateSortKey::SalaryExpectation => "salary_expectation",
    }
}

/// Where a candidate's attributes are, for a plan's filter to become a list's `WHERE` (ADR 0040).
pub struct CandidateColumns;

impl Columns for CandidateColumns {
    type Resource = Candidate;

    fn column(attr: &str) -> Option<Column> {
        match attr {
            "id" => Some(Column::uuid("id")),
            "status" => Some(Column::text("status")),
            _ => None,
        }
    }
}

const COLUMNS: &str = "id, name, email, skills, seniority, location, remote_preference, \
                       salary_expectation, status, notes, created_at, version";

#[derive(sqlx::FromRow)]
struct CandidateRow {
    id: Uuid,
    name: String,
    email: Option<String>,
    skills: Vec<String>,
    seniority: String,
    location: String,
    remote_preference: String,
    salary_expectation: Option<i64>,
    status: String,
    notes: String,
    created_at: DateTime<Utc>,
    version: i64,
}

fn parsed<T: FromStr>(raw: &str) -> AppResult<T> {
    T::from_str(raw).map_err(|_| {
        AppError::internal(std::io::Error::other(format!(
            "unknown stored value {raw:?}"
        )))
    })
}

impl CandidateRow {
    fn restore(r: Self) -> AppResult<Versioned<Candidate>> {
        let profile = CandidateProfile {
            name: r.name,
            email: r.email,
            skills: r.skills,
            seniority: parsed(&r.seniority)?,
            location: r.location,
            remote_preference: parsed(&r.remote_preference)?,
            salary_expectation: r.salary_expectation,
            status: parsed(&r.status)?,
            notes: r.notes,
        };
        Ok(Versioned {
            entity: Candidate::restore(r.id.into(), profile, r.created_at),
            version: Version::from_i64(r.version),
        })
    }
}

fn like_pattern(text: &str) -> String {
    let escaped = text
        .trim()
        .replace('\\', "\\\\")
        .replace('%', "\\%")
        .replace('_', "\\_");
    format!("%{escaped}%")
}

fn push_filter(sql: &mut QueryBuilder<Postgres>, filter: &CandidateFilter, rows: &Rows) {
    sql.push(" WHERE TRUE");
    push_scope::<CandidateColumns>(sql, Clause::And, rows);
    if let Some(status) = filter.status {
        sql.push(" AND status = ").push_bind(status.as_str());
    }
    if let Some(seniority) = filter.seniority {
        sql.push(" AND seniority = ").push_bind(seniority.as_str());
    }
    if let Some(remote) = filter.remote_preference {
        sql.push(" AND remote_preference = ")
            .push_bind(remote.as_str());
    }
    if let Some(skill) = filter
        .skill
        .as_deref()
        .map(str::trim)
        .filter(|s| !s.is_empty())
    {
        sql.push(" AND EXISTS (SELECT 1 FROM unnest(skills) s WHERE lower(s) = lower(")
            .push_bind(skill.to_string())
            .push("))");
    }
    if let Some(text) = filter.text.as_deref().filter(|t| !t.trim().is_empty()) {
        let pattern = like_pattern(text);
        sql.push(" AND (name ILIKE ")
            .push_bind(pattern.clone())
            .push(" OR email ILIKE ")
            .push_bind(pattern.clone())
            .push(" OR location ILIKE ")
            .push_bind(pattern)
            .push(")");
    }
}

#[async_trait::async_trait]
impl CandidateRepository for PgCandidateRepository {
    async fn get(&self, id: CandidateId) -> AppResult<Option<Versioned<Candidate>>> {
        let row = sqlx::query_as!(
            CandidateRow,
            r#"SELECT id, name, email, skills, seniority, location, remote_preference,
                      salary_expectation, status, notes, created_at, version
               FROM candidates.candidate WHERE id = $1"#,
            id.as_uuid(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::internal)?;
        row.map(CandidateRow::restore).transpose()
    }

    async fn names(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        let rows = sqlx::query!(
            "SELECT id, name FROM candidates.candidate WHERE id = ANY($1)",
            ids,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::internal)?;
        Ok(rows.into_iter().map(|r| (r.id, r.name)).collect())
    }

    async fn list(
        &self,
        query: &ListQuery<CandidateSortKey>,
        filter: &CandidateFilter,
        rows: &Rows,
    ) -> AppResult<Listed<Versioned<Candidate>>> {
        let mut sql = QueryBuilder::new(format!("SELECT {COLUMNS} FROM candidates.candidate"));
        push_filter(&mut sql, filter, rows);
        push_list_clauses(&mut sql, query, sort_column, "created_at DESC, id");
        let found: Vec<CandidateRow> = sql
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;

        let total = match query.page {
            Some(_) => {
                let mut count = QueryBuilder::new("SELECT COUNT(*) FROM candidates.candidate");
                push_filter(&mut count, filter, rows);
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

        Ok(Listed {
            items: found
                .into_iter()
                .map(CandidateRow::restore)
                .collect::<AppResult<_>>()?,
            total,
        })
    }

    async fn save(
        &self,
        tx: &mut Tx,
        candidate: &Candidate,
        expected: Expected,
    ) -> AppResult<Version> {
        match expected {
            // A duplicate id is an internal error: ids are minted, not client-chosen.
            Expected::New => {
                let version = sqlx::query_scalar!(
                    r#"
                    INSERT INTO candidates.candidate (id, name, email, skills, seniority, location,
                        remote_preference, salary_expectation, status, notes, created_at, version)
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 1)
                    RETURNING version
                    "#,
                    candidate.id().as_uuid(),
                    candidate.name(),
                    candidate.email(),
                    candidate.skills(),
                    candidate.seniority().as_str(),
                    candidate.location(),
                    candidate.remote_preference().as_str(),
                    candidate.salary_expectation(),
                    candidate.status().as_str(),
                    candidate.notes(),
                    candidate.created_at(),
                )
                .fetch_one(conn(tx))
                .await
                .map_err(AppError::internal)?;
                Ok(Version::from_i64(version))
            }
            Expected::Version(expected) => {
                let updated = sqlx::query_scalar!(
                    r#"
                    UPDATE candidates.candidate
                    SET name = $2, email = $3, skills = $4, seniority = $5, location = $6,
                        remote_preference = $7, salary_expectation = $8, status = $9, notes = $10,
                        version = version + 1
                    WHERE id = $1 AND version = $11
                    RETURNING version
                    "#,
                    candidate.id().as_uuid(),
                    candidate.name(),
                    candidate.email(),
                    candidate.skills(),
                    candidate.seniority().as_str(),
                    candidate.location(),
                    candidate.remote_preference().as_str(),
                    candidate.salary_expectation(),
                    candidate.status().as_str(),
                    candidate.notes(),
                    expected.as_i64(),
                )
                .fetch_optional(conn(tx))
                .await
                .map_err(AppError::internal)?;

                updated.map(Version::from_i64).ok_or_else(|| {
                    AppError::precondition_failed("the candidate was modified by someone else")
                })
            }
        }
    }
}

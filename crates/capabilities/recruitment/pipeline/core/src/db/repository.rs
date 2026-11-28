use crate::application::{
    ApplicationRepository, ApplicationSortKey, Expected, ListQuery, Listed, Tx, Version, Versioned,
};
use crate::domain::{Application, ApplicationId};
use app_authz::Rows;
use app_db::{Clause, Column, Columns, conn, push_list_clauses, push_scope};
use app_error::{AppError, AppResult};
use chrono::{DateTime, Utc};
use sqlx::{PgPool, QueryBuilder};
use uuid::Uuid;

pub struct PgApplicationRepository {
    pool: PgPool,
}

impl PgApplicationRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn sort_column(key: ApplicationSortKey) -> &'static str {
    match key {
        ApplicationSortKey::Name => "name",
        ApplicationSortKey::CreatedAt => "created_at",
    }
}

/// Where a application's attributes are, for a plan's filter to become a list's `WHERE` (ADR 0040).
pub struct ApplicationColumns;

impl Columns for ApplicationColumns {
    type Resource = Application;

    fn column(attr: &str) -> Option<Column> {
        match attr {
            "id" => Some(Column::uuid("id")),
            _ => None,
        }
    }
}

/// Lists build their SQL at runtime (the sort varies), so they can't use `query!`.
#[derive(sqlx::FromRow)]
struct ApplicationRow {
    id: Uuid,
    name: String,
    created_at: DateTime<Utc>,
    version: i64,
}

impl ApplicationRow {
    fn restore(r: Self) -> Versioned<Application> {
        Versioned {
            entity: Application::restore(r.id.into(), r.name, r.created_at),
            version: Version::from_i64(r.version),
        }
    }
}

#[async_trait::async_trait]
impl ApplicationRepository for PgApplicationRepository {
    async fn get(&self, id: ApplicationId) -> AppResult<Option<Versioned<Application>>> {
        let rec = sqlx::query!(
            r#"SELECT id, name, created_at, version FROM pipeline.application WHERE id = $1"#,
            id.as_uuid(),
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::internal)?;

        Ok(rec.map(|r| Versioned {
            entity: Application::restore(r.id.into(), r.name, r.created_at),
            version: Version::from_i64(r.version),
        }))
    }

    async fn list(
        &self,
        query: &ListQuery<ApplicationSortKey>,
        rows: &Rows,
    ) -> AppResult<Listed<Versioned<Application>>> {
        let mut sql =
            QueryBuilder::new("SELECT id, name, created_at, version FROM pipeline.application");
        push_scope::<ApplicationColumns>(&mut sql, Clause::Where, rows);
        push_list_clauses(&mut sql, query, sort_column, "created_at DESC, id");
        let found: Vec<ApplicationRow> = sql
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;

        let total = match query.page {
            Some(_) => {
                let mut count = QueryBuilder::new("SELECT COUNT(*) FROM pipeline.application");
                push_scope::<ApplicationColumns>(&mut count, Clause::Where, rows);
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
            items: found.into_iter().map(ApplicationRow::restore).collect(),
            total,
        })
    }

    async fn save(
        &self,
        tx: &mut Tx,
        application: &Application,
        expected: Expected,
    ) -> AppResult<Version> {
        match expected {
            // A duplicate id is an internal error: ids are minted, not client-chosen.
            Expected::New => {
                let version = sqlx::query_scalar!(
                    r#"
                    INSERT INTO pipeline.application (id, name, created_at, version)
                    VALUES ($1, $2, $3, 1)
                    RETURNING version
                    "#,
                    application.id().as_uuid(),
                    application.name(),
                    application.created_at(),
                )
                .fetch_one(conn(tx))
                .await
                .map_err(AppError::internal)?;
                Ok(Version::from_i64(version))
            }
            // No row updated ⇒ the application changed since the caller read it.
            Expected::Version(expected) => {
                let updated = sqlx::query_scalar!(
                    r#"
                    UPDATE pipeline.application
                    SET name = $2, version = version + 1
                    WHERE id = $1 AND version = $3
                    RETURNING version
                    "#,
                    application.id().as_uuid(),
                    application.name(),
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

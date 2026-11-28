use super::{SUBJECT_NAMES, subject_from};
use crate::application::{
    ActivityFilter, ActivityRepository, ActivitySortKey, ActivityView, Expected, ListQuery, Listed,
    Tx, Version, Versioned,
};
use crate::domain::{Activity, ActivityId, ActivityKind};
use app_authz::Rows;
use app_db::{Clause, Column, Columns, conn, push_list_clauses, push_scope};
use app_error::{AppError, AppResult};
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

pub struct PgActivityRepository {
    pool: PgPool,
}

impl PgActivityRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

/// Where an activity's attributes are, for a plan's filter (ADR 0040).
pub struct ActivityColumns;

impl Columns for ActivityColumns {
    type Resource = Activity;

    fn column(attr: &str) -> Option<Column> {
        match attr {
            "id" => Some(Column::uuid("r.id")),
            "loggedBy" => Some(Column::text("r.logged_by")),
            _ => None,
        }
    }
}

fn sort_column(key: ActivitySortKey) -> &'static str {
    match key {
        ActivitySortKey::OccurredAt => "r.occurred_at",
        ActivitySortKey::CreatedAt => "r.created_at",
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    subject_kind: String,
    subject_id: Uuid,
    subject_client_id: Option<Uuid>,
    kind: String,
    summary: String,
    body: String,
    occurred_at: DateTime<Utc>,
    logged_by: String,
    created_at: DateTime<Utc>,
    version: i64,
    subject_name: Option<String>,
    client_name: Option<String>,
}

impl Row {
    fn into_view(self) -> AppResult<ActivityView> {
        let subject = subject_from(
            Some(self.subject_kind),
            Some(self.subject_id),
            self.subject_client_id,
        )?
        .expect("both present");
        let kind = ActivityKind::parse(&self.kind).ok_or_else(|| {
            AppError::internal(std::io::Error::other(format!(
                "unknown activity kind {}",
                self.kind
            )))
        })?;
        Ok(ActivityView {
            activity: Versioned {
                entity: Activity::restore(
                    self.id.into(),
                    subject,
                    kind,
                    self.summary,
                    self.body,
                    self.occurred_at,
                    self.logged_by,
                    self.created_at,
                ),
                version: Version::from_i64(self.version),
            },
            subject_name: self.subject_name,
            client_name: self.client_name,
        })
    }
}

fn select() -> QueryBuilder<Postgres> {
    QueryBuilder::new(format!(
        "SELECT r.id, r.subject_kind, r.subject_id, r.subject_client_id, r.kind, r.summary, \
         r.body, r.occurred_at, r.logged_by, r.created_at, r.version, {SUBJECT_NAMES} \
         FROM crm.activity r WHERE TRUE"
    ))
}

fn push_filter(sql: &mut QueryBuilder<Postgres>, filter: &ActivityFilter) {
    if let Some((kind, id)) = filter.subject {
        sql.push(" AND r.subject_kind = ")
            .push_bind(kind.as_str())
            .push(" AND r.subject_id = ")
            .push_bind(id);
    }
    if let Some(client) = filter.client {
        sql.push(" AND ((r.subject_kind = 'client' AND r.subject_id = ")
            .push_bind(client)
            .push(") OR r.subject_client_id = ")
            .push_bind(client)
            .push(")");
    }
}

#[async_trait::async_trait]
impl ActivityRepository for PgActivityRepository {
    async fn get(&self, id: ActivityId) -> AppResult<Option<Versioned<Activity>>> {
        Ok(self.view(id).await?.map(|v| v.activity))
    }

    async fn view(&self, id: ActivityId) -> AppResult<Option<ActivityView>> {
        let mut sql = select();
        sql.push(" AND r.id = ").push_bind(id.as_uuid());
        let row: Option<Row> = sql
            .build_query_as()
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::internal)?;
        row.map(Row::into_view).transpose()
    }

    async fn list(
        &self,
        filter: &ActivityFilter,
        query: &ListQuery<ActivitySortKey>,
        rows: &Rows,
    ) -> AppResult<Listed<ActivityView>> {
        let mut sql = select();
        push_filter(&mut sql, filter);
        push_scope::<ActivityColumns>(&mut sql, Clause::And, rows);
        push_list_clauses(&mut sql, query, sort_column, "r.occurred_at DESC, r.id");
        let found: Vec<Row> = sql
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;
        let total = match query.page {
            Some(_) => {
                let mut count = QueryBuilder::new("SELECT COUNT(*) FROM crm.activity r WHERE TRUE");
                push_filter(&mut count, filter);
                push_scope::<ActivityColumns>(&mut count, Clause::And, rows);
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
                .map(Row::into_view)
                .collect::<AppResult<_>>()?,
            total,
        })
    }

    async fn save(&self, tx: &mut Tx, a: &Activity, expected: Expected) -> AppResult<Version> {
        let subject = a.subject();
        match expected {
            Expected::New => {
                let version = sqlx::query_scalar!(
                    r#"
                    INSERT INTO crm.activity (id, subject_kind, subject_id, subject_client_id,
                        kind, summary, body, occurred_at, logged_by, created_at, version)
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 1)
                    RETURNING version
                    "#,
                    a.id().as_uuid(),
                    subject.kind().as_str(),
                    subject.id(),
                    subject.client_id(),
                    a.kind().as_str(),
                    a.summary(),
                    a.body(),
                    a.occurred_at(),
                    a.logged_by(),
                    a.created_at(),
                )
                .fetch_one(conn(tx))
                .await
                .map_err(AppError::internal)?;
                Ok(Version::from_i64(version))
            }
            Expected::Version(expected) => {
                let updated = sqlx::query_scalar!(
                    r#"
                    UPDATE crm.activity
                    SET kind = $2, summary = $3, body = $4, occurred_at = $5, version = version + 1
                    WHERE id = $1 AND version = $6
                    RETURNING version
                    "#,
                    a.id().as_uuid(),
                    a.kind().as_str(),
                    a.summary(),
                    a.body(),
                    a.occurred_at(),
                    expected.as_i64(),
                )
                .fetch_optional(conn(tx))
                .await
                .map_err(AppError::internal)?;
                updated.map(Version::from_i64).ok_or_else(|| {
                    AppError::precondition_failed("the activity was modified by someone else")
                })
            }
        }
    }

    async fn delete(&self, tx: &mut Tx, id: ActivityId, expected: Version) -> AppResult<()> {
        let deleted = sqlx::query_scalar!(
            "DELETE FROM crm.activity WHERE id = $1 AND version = $2 RETURNING id",
            id.as_uuid(),
            expected.as_i64(),
        )
        .fetch_optional(conn(tx))
        .await
        .map_err(AppError::internal)?;
        deleted.map(|_| ()).ok_or_else(|| {
            AppError::precondition_failed("the activity was modified by someone else")
        })
    }
}

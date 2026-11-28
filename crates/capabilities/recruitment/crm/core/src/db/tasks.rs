use super::{SUBJECT_NAMES, subject_from};
use crate::application::{
    DueWindow, Expected, ListQuery, Listed, TaskFilter, TaskRepository, TaskSortKey, TaskView, Tx,
    Version, Versioned,
};
use crate::domain::{Task, TaskId};
use app_authz::Rows;
use app_db::{Clause, Column, Columns, conn, push_list_clauses, push_scope};
use app_error::{AppError, AppResult};
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

pub struct PgTaskRepository {
    pool: PgPool,
}

impl PgTaskRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

pub struct TaskColumns;

impl Columns for TaskColumns {
    type Resource = Task;

    fn column(attr: &str) -> Option<Column> {
        match attr {
            "id" => Some(Column::uuid("r.id")),
            "owner" => Some(Column::text("r.owner")),
            _ => None,
        }
    }
}

fn sort_column(key: TaskSortKey) -> &'static str {
    match key {
        TaskSortKey::DueOn => "r.due_on",
        TaskSortKey::CreatedAt => "r.created_at",
    }
}

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    title: String,
    notes: String,
    due_on: NaiveDate,
    owner: String,
    subject_kind: Option<String>,
    subject_id: Option<Uuid>,
    subject_client_id: Option<Uuid>,
    completed_at: Option<DateTime<Utc>>,
    announced_due_on: Option<NaiveDate>,
    created_at: DateTime<Utc>,
    version: i64,
    subject_name: Option<String>,
}

impl Row {
    fn into_view(self) -> AppResult<TaskView> {
        let subject = subject_from(self.subject_kind, self.subject_id, self.subject_client_id)?;
        Ok(TaskView {
            task: Versioned {
                entity: Task::restore(
                    self.id.into(),
                    self.title,
                    self.notes,
                    self.due_on,
                    self.owner,
                    subject,
                    self.completed_at,
                    self.announced_due_on,
                    self.created_at,
                ),
                version: Version::from_i64(self.version),
            },
            subject_name: self.subject_name,
        })
    }
}

fn select() -> QueryBuilder<Postgres> {
    QueryBuilder::new(format!(
        "SELECT r.id, r.title, r.notes, r.due_on, r.owner, r.subject_kind, r.subject_id, \
         r.subject_client_id, r.completed_at, r.announced_due_on, r.created_at, r.version, \
         {SUBJECT_NAMES} FROM crm.task r WHERE TRUE"
    ))
}

fn push_filter(sql: &mut QueryBuilder<Postgres>, filter: &TaskFilter) {
    if let Some(owner) = &filter.owner {
        sql.push(" AND r.owner = ").push_bind(owner.clone());
    }
    match filter.done {
        Some(true) => {
            sql.push(" AND r.completed_at IS NOT NULL");
        }
        Some(false) => {
            sql.push(" AND r.completed_at IS NULL");
        }
        None => {}
    }
    if let Some((window, today)) = filter.due {
        sql.push(" AND r.completed_at IS NULL AND r.due_on ");
        sql.push(match window {
            DueWindow::Today => "= ",
            DueWindow::Overdue => "< ",
            DueWindow::TodayOrOverdue => "<= ",
            DueWindow::Upcoming => "> ",
        });
        sql.push_bind(today);
    }
    if let Some((kind, id)) = filter.subject {
        sql.push(" AND r.subject_kind = ")
            .push_bind(kind.as_str())
            .push(" AND r.subject_id = ")
            .push_bind(id);
    }
}

#[async_trait::async_trait]
impl TaskRepository for PgTaskRepository {
    async fn get(&self, id: TaskId) -> AppResult<Option<Versioned<Task>>> {
        Ok(self.view(id).await?.map(|v| v.task))
    }

    async fn view(&self, id: TaskId) -> AppResult<Option<TaskView>> {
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
        filter: &TaskFilter,
        query: &ListQuery<TaskSortKey>,
        rows: &Rows,
    ) -> AppResult<Listed<TaskView>> {
        let mut sql = select();
        push_filter(&mut sql, filter);
        push_scope::<TaskColumns>(&mut sql, Clause::And, rows);
        push_list_clauses(&mut sql, query, sort_column, "r.due_on, r.id");
        let found: Vec<Row> = sql
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;
        let total = match query.page {
            Some(_) => {
                let mut count = QueryBuilder::new("SELECT COUNT(*) FROM crm.task r WHERE TRUE");
                push_filter(&mut count, filter);
                push_scope::<TaskColumns>(&mut count, Clause::And, rows);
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

    async fn save(&self, tx: &mut Tx, t: &Task, expected: Expected) -> AppResult<Version> {
        let subject = t.subject();
        let kind = subject.map(|s| s.kind().as_str());
        let subject_id = subject.map(|s| s.id());
        let client_id = subject.and_then(|s| s.client_id());
        match expected {
            Expected::New => {
                let version = sqlx::query_scalar!(
                    r#"
                    INSERT INTO crm.task (id, title, notes, due_on, owner, subject_kind,
                        subject_id, subject_client_id, completed_at, announced_due_on,
                        created_at, version)
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, 1)
                    RETURNING version
                    "#,
                    t.id().as_uuid(),
                    t.title(),
                    t.notes(),
                    t.due_on(),
                    t.owner(),
                    kind,
                    subject_id,
                    client_id,
                    t.completed_at(),
                    t.announced_due_on(),
                    t.created_at(),
                )
                .fetch_one(conn(tx))
                .await
                .map_err(AppError::internal)?;
                Ok(Version::from_i64(version))
            }
            Expected::Version(expected) => {
                let updated = sqlx::query_scalar!(
                    r#"
                    UPDATE crm.task
                    SET title = $2, notes = $3, due_on = $4, owner = $5, subject_kind = $6,
                        subject_id = $7, subject_client_id = $8, completed_at = $9,
                        announced_due_on = $10, version = version + 1
                    WHERE id = $1 AND version = $11
                    RETURNING version
                    "#,
                    t.id().as_uuid(),
                    t.title(),
                    t.notes(),
                    t.due_on(),
                    t.owner(),
                    kind,
                    subject_id,
                    client_id,
                    t.completed_at(),
                    t.announced_due_on(),
                    expected.as_i64(),
                )
                .fetch_optional(conn(tx))
                .await
                .map_err(AppError::internal)?;
                updated.map(Version::from_i64).ok_or_else(|| {
                    AppError::precondition_failed("the task was modified by someone else")
                })
            }
        }
    }
}

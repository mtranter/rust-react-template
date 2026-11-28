use crate::application::{
    Expected, LeadFilter, LeadRepository, LeadSortKey, ListQuery, Listed, Tx, Version, Versioned,
};
use crate::domain::{Lead, LeadId, LeadStage};
use app_authz::Rows;
use app_db::{Clause, Column, Columns, conn, push_list_clauses, push_scope};
use app_error::{AppError, AppResult};
use chrono::{DateTime, Utc};
use sqlx::{PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

pub struct PgLeadRepository {
    pool: PgPool,
}

impl PgLeadRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

pub struct LeadColumns;

impl Columns for LeadColumns {
    type Resource = Lead;

    fn column(attr: &str) -> Option<Column> {
        match attr {
            "id" => Some(Column::uuid("id")),
            "owner" => Some(Column::text("owner")),
            _ => None,
        }
    }
}

fn sort_column(key: LeadSortKey) -> &'static str {
    match key {
        LeadSortKey::CreatedAt => "created_at",
        LeadSortKey::Company => "lower(company)",
        LeadSortKey::EstimatedValue => "estimated_value",
    }
}

const COLUMNS: &str = "id, company, contact_name, contact_email, estimated_value, owner, notes, \
    stage, client_id, created_at, version";

#[derive(sqlx::FromRow)]
struct Row {
    id: Uuid,
    company: String,
    contact_name: Option<String>,
    contact_email: Option<String>,
    estimated_value: Option<i64>,
    owner: String,
    notes: String,
    stage: String,
    client_id: Option<Uuid>,
    created_at: DateTime<Utc>,
    version: i64,
}

impl Row {
    fn restore(self) -> AppResult<Versioned<Lead>> {
        let stage = LeadStage::parse(&self.stage).ok_or_else(|| {
            AppError::internal(std::io::Error::other(format!(
                "unknown lead stage {}",
                self.stage
            )))
        })?;
        Ok(Versioned {
            entity: Lead::restore(
                self.id.into(),
                self.company,
                self.contact_name,
                self.contact_email,
                self.estimated_value,
                self.owner,
                self.notes,
                stage,
                self.client_id,
                self.created_at,
            ),
            version: Version::from_i64(self.version),
        })
    }
}

fn push_filter(sql: &mut QueryBuilder<Postgres>, filter: &LeadFilter) {
    if let Some(stage) = filter.stage {
        sql.push(" AND stage = ").push_bind(stage.as_str());
    }
    if let Some(owner) = &filter.owner {
        sql.push(" AND owner = ").push_bind(owner.clone());
    }
}

#[async_trait::async_trait]
impl LeadRepository for PgLeadRepository {
    async fn get(&self, id: LeadId) -> AppResult<Option<Versioned<Lead>>> {
        let mut sql = QueryBuilder::new(format!("SELECT {COLUMNS} FROM crm.lead WHERE id = "));
        sql.push_bind(id.as_uuid());
        let row: Option<Row> = sql
            .build_query_as()
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::internal)?;
        row.map(Row::restore).transpose()
    }

    async fn list(
        &self,
        filter: &LeadFilter,
        query: &ListQuery<LeadSortKey>,
        rows: &Rows,
    ) -> AppResult<Listed<Versioned<Lead>>> {
        let mut sql = QueryBuilder::new(format!("SELECT {COLUMNS} FROM crm.lead WHERE TRUE"));
        push_filter(&mut sql, filter);
        push_scope::<LeadColumns>(&mut sql, Clause::And, rows);
        push_list_clauses(&mut sql, query, sort_column, "created_at DESC, id");
        let found: Vec<Row> = sql
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;
        let total = match query.page {
            Some(_) => {
                let mut count = QueryBuilder::new("SELECT COUNT(*) FROM crm.lead WHERE TRUE");
                push_filter(&mut count, filter);
                push_scope::<LeadColumns>(&mut count, Clause::And, rows);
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
                .map(Row::restore)
                .collect::<AppResult<_>>()?,
            total,
        })
    }

    async fn save(&self, tx: &mut Tx, l: &Lead, expected: Expected) -> AppResult<Version> {
        match expected {
            Expected::New => {
                let version = sqlx::query_scalar!(
                    r#"
                    INSERT INTO crm.lead (id, company, contact_name, contact_email,
                        estimated_value, owner, notes, stage, client_id, created_at, version)
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, 1)
                    RETURNING version
                    "#,
                    l.id().as_uuid(),
                    l.company(),
                    l.contact_name(),
                    l.contact_email(),
                    l.estimated_value(),
                    l.owner(),
                    l.notes(),
                    l.stage().as_str(),
                    l.client_id(),
                    l.created_at(),
                )
                .fetch_one(conn(tx))
                .await
                .map_err(AppError::internal)?;
                Ok(Version::from_i64(version))
            }
            Expected::Version(expected) => {
                let updated = sqlx::query_scalar!(
                    r#"
                    UPDATE crm.lead
                    SET company = $2, contact_name = $3, contact_email = $4,
                        estimated_value = $5, owner = $6, notes = $7, stage = $8,
                        client_id = $9, version = version + 1
                    WHERE id = $1 AND version = $10
                    RETURNING version
                    "#,
                    l.id().as_uuid(),
                    l.company(),
                    l.contact_name(),
                    l.contact_email(),
                    l.estimated_value(),
                    l.owner(),
                    l.notes(),
                    l.stage().as_str(),
                    l.client_id(),
                    expected.as_i64(),
                )
                .fetch_optional(conn(tx))
                .await
                .map_err(AppError::internal)?;
                updated.map(Version::from_i64).ok_or_else(|| {
                    AppError::precondition_failed("the lead was modified by someone else")
                })
            }
        }
    }
}

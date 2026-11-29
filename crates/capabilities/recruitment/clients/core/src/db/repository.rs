use super::contacts;
use crate::application::{
    ClientRepository, ClientSortKey, Expected, ListQuery, Listed, Tx, Version, Versioned,
};
use crate::domain::{Client, ClientId, ClientStatus};
use app_authz::Rows;
use app_db::{Clause, Column, Columns, conn, push_list_clauses, push_scope};
use app_error::{AppError, AppResult};
use chrono::{DateTime, Utc};
use sqlx::{PgPool, QueryBuilder};
use std::collections::HashMap;
use uuid::Uuid;

pub struct PgClientRepository {
    pool: PgPool,
}

impl PgClientRepository {
    pub fn new(pool: PgPool) -> Self {
        Self { pool }
    }
}

fn sort_column(key: ClientSortKey) -> &'static str {
    match key {
        ClientSortKey::Name => "name",
        ClientSortKey::CreatedAt => "created_at",
        ClientSortKey::Fee => "fee_basis_points",
    }
}

/// Where a client's attributes are, for a plan's filter to become a list's `WHERE` (ADR 0040).
pub struct ClientColumns;

impl Columns for ClientColumns {
    type Resource = Client;

    fn column(attr: &str) -> Option<Column> {
        match attr {
            "id" => Some(Column::uuid("id")),
            "owner" => Some(Column::text("owner")),
            _ => None,
        }
    }
}

const COLUMNS: &str =
    "id, name, industry, website, fee_basis_points, status, owner, notes, created_at, version";

/// Lists build their SQL at runtime (the sort varies), so they can't use `query!`.
#[derive(sqlx::FromRow)]
struct ClientRow {
    id: Uuid,
    name: String,
    industry: Option<String>,
    website: Option<String>,
    fee_basis_points: i32,
    status: String,
    owner: Option<String>,
    notes: String,
    created_at: DateTime<Utc>,
    version: i64,
}

impl ClientRow {
    fn restore(self, contacts: Vec<crate::domain::Contact>) -> AppResult<Versioned<Client>> {
        let status = ClientStatus::parse(&self.status).ok_or_else(|| {
            AppError::internal(std::io::Error::other(format!(
                "unknown client status {}",
                self.status
            )))
        })?;
        Ok(Versioned {
            entity: Client::restore(
                self.id.into(),
                self.name,
                self.industry,
                self.website,
                u32::try_from(self.fee_basis_points).map_err(AppError::internal)?,
                status,
                self.owner,
                self.notes,
                contacts,
                self.created_at,
            ),
            version: Version::from_i64(self.version),
        })
    }
}

impl PgClientRepository {
    async fn with_contacts(&self, rows: Vec<ClientRow>) -> AppResult<Vec<Versioned<Client>>> {
        let ids: Vec<Uuid> = rows.iter().map(|r| r.id).collect();
        let mut contacts = contacts::of(&self.pool, &ids).await?;
        rows.into_iter()
            .map(|r| {
                let own = contacts.remove(&r.id).unwrap_or_default();
                r.restore(own)
            })
            .collect()
    }
}

#[async_trait::async_trait]
impl ClientRepository for PgClientRepository {
    async fn get(&self, id: ClientId) -> AppResult<Option<Versioned<Client>>> {
        let mut sql =
            QueryBuilder::new(format!("SELECT {COLUMNS} FROM clients.client WHERE id = "));
        sql.push_bind(id.as_uuid());
        let found: Option<ClientRow> = sql
            .build_query_as()
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::internal)?;
        match found {
            Some(row) => Ok(self.with_contacts(vec![row]).await?.pop()),
            None => Ok(None),
        }
    }

    async fn names(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        let rows = sqlx::query!(
            "SELECT id, name FROM clients.client WHERE id = ANY($1)",
            ids
        )
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::internal)?;
        Ok(rows.into_iter().map(|r| (r.id, r.name)).collect())
    }

    async fn list(
        &self,
        query: &ListQuery<ClientSortKey>,
        rows: &Rows,
    ) -> AppResult<Listed<Versioned<Client>>> {
        let mut sql = QueryBuilder::new(format!("SELECT {COLUMNS} FROM clients.client"));
        push_scope::<ClientColumns>(&mut sql, Clause::Where, rows);
        push_list_clauses(&mut sql, query, sort_column, "created_at DESC, id");
        let found: Vec<ClientRow> = sql
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;

        let total = match query.page {
            Some(_) => {
                let mut count = QueryBuilder::new("SELECT COUNT(*) FROM clients.client");
                push_scope::<ClientColumns>(&mut count, Clause::Where, rows);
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
            items: self.with_contacts(found).await?,
            total,
        })
    }

    async fn save(&self, tx: &mut Tx, client: &Client, expected: Expected) -> AppResult<Version> {
        let fee = i32::try_from(client.fee_basis_points()).map_err(AppError::internal)?;
        let version = match expected {
            // A duplicate id is an internal error: ids are minted, not client-chosen.
            Expected::New => {
                let version = sqlx::query_scalar!(
                    r#"
                    INSERT INTO clients.client
                        (id, name, industry, website, fee_basis_points, status, owner, notes, created_at, version)
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, 1)
                    RETURNING version
                    "#,
                    client.id().as_uuid(),
                    client.name(),
                    client.industry(),
                    client.website(),
                    fee,
                    client.status().as_str(),
                    client.owner(),
                    client.notes(),
                    client.created_at(),
                )
                .fetch_one(conn(tx))
                .await
                .map_err(AppError::internal)?;
                Version::from_i64(version)
            }
            // No row updated ⇒ the client changed since the caller read it.
            Expected::Version(expected) => {
                let updated = sqlx::query_scalar!(
                    r#"
                    UPDATE clients.client
                    SET name = $2, industry = $3, website = $4, fee_basis_points = $5,
                        status = $6, owner = $7, notes = $8, version = version + 1
                    WHERE id = $1 AND version = $9
                    RETURNING version
                    "#,
                    client.id().as_uuid(),
                    client.name(),
                    client.industry(),
                    client.website(),
                    fee,
                    client.status().as_str(),
                    client.owner(),
                    client.notes(),
                    expected.as_i64(),
                )
                .fetch_optional(conn(tx))
                .await
                .map_err(AppError::internal)?;

                updated.map(Version::from_i64).ok_or_else(|| {
                    AppError::precondition_failed("the client was modified by someone else")
                })?
            }
        };
        contacts::replace(tx, client).await?;
        Ok(version)
    }
}

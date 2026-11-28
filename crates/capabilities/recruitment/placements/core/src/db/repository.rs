use crate::application::{
    Expected, ListQuery, Listed, PlacementFilter, PlacementListing, PlacementRepository,
    PlacementSortKey, Tx, Version, Versioned,
};
use crate::db::COPIES;
use crate::domain::{Placement, PlacementFollowUp, PlacementId, PlacementStatus, PlacementTerms};
use app_authz::Rows;
use app_db::{Clause, Column, Columns, Generations, conn, push_list_clauses, push_scope};
use app_error::{AppError, AppResult};
use chrono::{DateTime, NaiveDate, Utc};
use sqlx::{PgPool, Postgres, QueryBuilder};
use uuid::Uuid;

pub struct PgPlacementRepository {
    pool: PgPool,
    copies: Generations<()>,
}

impl PgPlacementRepository {
    pub fn new(pool: PgPool) -> Self {
        let copies = Generations::new(pool.clone()).then((), COPIES);
        Self { pool, copies }
    }
}

fn sort_column(key: PlacementSortKey) -> &'static str {
    match key {
        PlacementSortKey::PlacedOn => "p.placed_on",
        PlacementSortKey::Salary => "p.salary",
        PlacementSortKey::Fee => "(p.salary * p.fee_basis_points / 10000)",
        PlacementSortKey::CandidateName => "lower(ca.name)",
        PlacementSortKey::ClientName => "lower(cl.name)",
    }
}

/// Where a placement's attributes are, for a plan's filter to become a list's
/// `WHERE` (ADR 0040). Lists alias `placements.placement` as `p`.
pub struct PlacementColumns;

impl Columns for PlacementColumns {
    type Resource = Placement;

    fn column(attr: &str) -> Option<Column> {
        match attr {
            "id" => Some(Column::uuid("p.id")),
            "clientId" => Some(Column::uuid("p.client_id")),
            "status" => Some(Column::text("p.status")),
            _ => None,
        }
    }
}

const COLUMNS: &str = "p.id, p.application_id, p.candidate_id, p.job_id, p.client_id, p.salary, \
                       p.fee_basis_points, p.placed_on, p.start_date, p.guarantee_days, \
                       p.status, p.created_at, p.version";

#[derive(sqlx::FromRow)]
struct PlacementRow {
    id: Uuid,
    application_id: Uuid,
    candidate_id: Uuid,
    job_id: Uuid,
    client_id: Uuid,
    salary: i64,
    fee_basis_points: i32,
    placed_on: NaiveDate,
    start_date: Option<NaiveDate>,
    guarantee_days: i32,
    status: String,
    created_at: DateTime<Utc>,
    version: i64,
}

fn corrupt(what: String) -> AppError {
    AppError::internal(std::io::Error::other(what))
}

impl PlacementRow {
    fn restore(self) -> AppResult<Versioned<Placement>> {
        let status = PlacementStatus::parse(&self.status)
            .ok_or_else(|| corrupt(format!("unknown placement status {}", self.status)))?;
        let fee_basis_points = u32::try_from(self.fee_basis_points).map_err(AppError::internal)?;
        let guarantee_days = u32::try_from(self.guarantee_days).map_err(AppError::internal)?;
        Ok(Versioned {
            entity: Placement::restore(
                self.id.into(),
                PlacementTerms {
                    application_id: self.application_id,
                    candidate_id: self.candidate_id,
                    job_id: self.job_id,
                    client_id: self.client_id,
                    salary: self.salary,
                    fee_basis_points,
                    placed_on: self.placed_on,
                },
                PlacementFollowUp {
                    start_date: self.start_date,
                    guarantee_days,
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
    placement: PlacementRow,
    candidate_name: Option<String>,
    job_title: Option<String>,
    client_name: Option<String>,
}

impl ListingRow {
    fn restore(self) -> AppResult<PlacementListing> {
        Ok(PlacementListing {
            placement: self.placement.restore()?,
            candidate_name: self.candidate_name,
            job_title: self.job_title,
            client_name: self.client_name,
        })
    }
}

fn push_from(sql: &mut QueryBuilder<Postgres>, filter: &PlacementFilter, rows: &Rows) {
    sql.push(
        " FROM placements.placement p \
         LEFT JOIN placements.candidate ca ON ca.id = p.candidate_id \
         LEFT JOIN placements.job j ON j.id = p.job_id \
         LEFT JOIN placements.client cl ON cl.id = p.client_id WHERE TRUE",
    );
    push_scope::<PlacementColumns>(sql, Clause::And, rows);
    if let Some(client_id) = filter.client_id {
        sql.push(" AND p.client_id = ").push_bind(client_id);
    }
    if let Some(status) = filter.status {
        sql.push(" AND p.status = ").push_bind(status.as_str());
    }
    if let Some(from) = filter.from {
        sql.push(" AND p.placed_on >= ").push_bind(from);
    }
    if let Some(to) = filter.to {
        sql.push(" AND p.placed_on <= ").push_bind(to);
    }
}

const NAMES: &str = ", ca.name AS candidate_name, j.title AS job_title, cl.name AS client_name";

#[async_trait::async_trait]
impl PlacementRepository for PgPlacementRepository {
    async fn get(&self, id: PlacementId) -> AppResult<Option<Versioned<Placement>>> {
        let mut sql = QueryBuilder::new(format!(
            "SELECT {COLUMNS} FROM placements.placement p WHERE p.id = "
        ));
        sql.push_bind(id.as_uuid());
        let found: Option<PlacementRow> = sql
            .build_query_as()
            .fetch_optional(&self.pool)
            .await
            .map_err(AppError::internal)?;
        found.map(PlacementRow::restore).transpose()
    }

    async fn of_application(&self, application_id: Uuid) -> AppResult<Option<PlacementId>> {
        let id = sqlx::query_scalar!(
            "SELECT id FROM placements.placement WHERE application_id = $1",
            application_id,
        )
        .fetch_optional(&self.pool)
        .await
        .map_err(AppError::internal)?;
        Ok(id.map(PlacementId::from_uuid))
    }

    async fn listing(&self, placement: Versioned<Placement>) -> AppResult<PlacementListing> {
        self.copies.serving().await?;
        let terms = placement.entity.terms();
        let names = sqlx::query!(
            r#"
            SELECT
                (SELECT name FROM placements.candidate WHERE id = $1) AS candidate_name,
                (SELECT title FROM placements.job WHERE id = $2) AS job_title,
                (SELECT name FROM placements.client WHERE id = $3) AS client_name
            "#,
            terms.candidate_id,
            terms.job_id,
            terms.client_id,
        )
        .fetch_one(&self.pool)
        .await
        .map_err(AppError::internal)?;
        Ok(PlacementListing {
            placement,
            candidate_name: names.candidate_name,
            job_title: names.job_title,
            client_name: names.client_name,
        })
    }

    async fn list(
        &self,
        query: &ListQuery<PlacementSortKey>,
        filter: &PlacementFilter,
        rows: &Rows,
    ) -> AppResult<Listed<PlacementListing>> {
        self.copies.serving().await?;
        let mut sql = QueryBuilder::new(format!("SELECT {COLUMNS}{NAMES}"));
        push_from(&mut sql, filter, rows);
        push_list_clauses(&mut sql, query, sort_column, "p.placed_on DESC, p.id");
        let found: Vec<ListingRow> = sql
            .build_query_as()
            .fetch_all(&self.pool)
            .await
            .map_err(AppError::internal)?;

        let total = match query.page {
            Some(_) => {
                let mut count = QueryBuilder::new("SELECT COUNT(*)");
                push_from(&mut count, filter, rows);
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
                .map(ListingRow::restore)
                .collect::<AppResult<_>>()?,
            total,
        })
    }

    async fn save(
        &self,
        tx: &mut Tx,
        placement: &Placement,
        expected: Expected,
    ) -> AppResult<Version> {
        let terms = placement.terms();
        let follow_up = placement.follow_up();
        let guarantee_days = i32::try_from(follow_up.guarantee_days).map_err(AppError::internal)?;
        match expected {
            // A duplicate id is an internal error: ids are minted, not client-chosen.
            Expected::New => {
                let fee_basis_points =
                    i32::try_from(terms.fee_basis_points).map_err(AppError::internal)?;
                let version = sqlx::query_scalar!(
                    r#"
                    INSERT INTO placements.placement (id, application_id, candidate_id, job_id,
                        client_id, salary, fee_basis_points, placed_on, start_date,
                        guarantee_days, status, created_at, version)
                    VALUES ($1, $2, $3, $4, $5, $6, $7, $8, $9, $10, $11, $12, 1)
                    RETURNING version
                    "#,
                    placement.id().as_uuid(),
                    terms.application_id,
                    terms.candidate_id,
                    terms.job_id,
                    terms.client_id,
                    terms.salary,
                    fee_basis_points,
                    terms.placed_on,
                    follow_up.start_date,
                    guarantee_days,
                    follow_up.status.as_str(),
                    placement.created_at(),
                )
                .fetch_one(conn(tx))
                .await
                .map_err(AppError::internal)?;
                Ok(Version::from_i64(version))
            }
            // No row updated ⇒ the placement changed since the caller read it.
            Expected::Version(expected) => {
                let updated = sqlx::query_scalar!(
                    r#"
                    UPDATE placements.placement
                    SET start_date = $2, guarantee_days = $3, status = $4, version = version + 1
                    WHERE id = $1 AND version = $5
                    RETURNING version
                    "#,
                    placement.id().as_uuid(),
                    follow_up.start_date,
                    guarantee_days,
                    follow_up.status.as_str(),
                    expected.as_i64(),
                )
                .fetch_optional(conn(tx))
                .await
                .map_err(AppError::internal)?;

                updated.map(Version::from_i64).ok_or_else(|| {
                    AppError::precondition_failed("the placement was modified by someone else")
                })
            }
        }
    }
}

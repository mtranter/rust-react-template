use crate::application::{ClientRevenue, MonthRevenue, RevenueReport, RevenueReports};
use crate::db::COPY_CLIENTS;
use app_db::Generations;
use app_error::{AppError, AppResult};
use chrono::NaiveDate;
use sqlx::PgPool;

/// Placements not fallen through, in the period: the fee each earns, as
/// `fee()` computes it, summed in SQL.
pub struct PgRevenueReports {
    pool: PgPool,
    client_copy: Generations<()>,
}

impl PgRevenueReports {
    pub fn new(pool: PgPool) -> Self {
        let client_copy = Generations::new(pool.clone()).then((), &[COPY_CLIENTS]);
        Self { pool, client_copy }
    }
}

#[async_trait::async_trait]
impl RevenueReports for PgRevenueReports {
    async fn revenue(
        &self,
        from: Option<NaiveDate>,
        to: Option<NaiveDate>,
    ) -> AppResult<RevenueReport> {
        self.client_copy.serving().await?;
        let by_month = sqlx::query!(
            r#"
            SELECT date_trunc('month', placed_on)::date AS "month!",
                   COUNT(*) AS "placements!",
                   COALESCE(SUM(salary * fee_basis_points / 10000), 0)::bigint AS "revenue!"
            FROM placements.placement
            WHERE status <> 'fell_through'
              AND ($1::date IS NULL OR placed_on >= $1)
              AND ($2::date IS NULL OR placed_on <= $2)
            GROUP BY 1 ORDER BY 1
            "#,
            from,
            to,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::internal)?;
        let by_client = sqlx::query!(
            r#"
            SELECT p.client_id, c.name AS "client_name?",
                   COUNT(*) AS "placements!",
                   COALESCE(SUM(p.salary * p.fee_basis_points / 10000), 0)::bigint AS "revenue!"
            FROM placements.placement p LEFT JOIN placements.client c ON c.id = p.client_id
            WHERE p.status <> 'fell_through'
              AND ($1::date IS NULL OR p.placed_on >= $1)
              AND ($2::date IS NULL OR p.placed_on <= $2)
            GROUP BY p.client_id, c.name ORDER BY 4 DESC, p.client_id
            "#,
            from,
            to,
        )
        .fetch_all(&self.pool)
        .await
        .map_err(AppError::internal)?;
        let by_month: Vec<MonthRevenue> = by_month
            .into_iter()
            .map(|r| MonthRevenue {
                month: r.month,
                placements: r.placements,
                revenue: r.revenue,
            })
            .collect();
        Ok(RevenueReport {
            placements: by_month.iter().map(|m| m.placements).sum(),
            revenue: by_month.iter().map(|m| m.revenue).sum(),
            by_month,
            by_client: by_client
                .into_iter()
                .map(|r| ClientRevenue {
                    client_id: r.client_id,
                    client_name: r.client_name,
                    placements: r.placements,
                    revenue: r.revenue,
                })
                .collect(),
        })
    }
}

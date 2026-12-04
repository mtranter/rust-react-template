use app_db::{Project, conn};
use app_error::{AppError, AppResult};
use app_events::TopicEnvelope;
use app_persistence::Tx;
use async_trait::async_trait;
use ui_settings_api::events::v1::{AppVisibilityEvent, AppVisibilityTopic};

pub const HIDDEN_APPS: &str = "search.hidden_apps";

/// The Apps the org hides (ADR 0052), whose entries no one finds.
pub struct HiddenApps;

#[async_trait]
impl Project<AppVisibilityTopic> for HiddenApps {
    fn removes(&self, _event: &AppVisibilityEvent) -> bool {
        false
    }

    async fn put(&self, tx: &mut Tx, event: &TopicEnvelope<AppVisibilityTopic>) -> AppResult<()> {
        sqlx::query!(
            r#"
            INSERT INTO search.hidden_apps (key, hidden) VALUES ($1, $2)
            ON CONFLICT (key) DO UPDATE SET hidden = EXCLUDED.hidden
            "#,
            event.key,
            &event.entity.hidden,
        )
        .execute(conn(tx))
        .await
        .map_err(AppError::internal)?;
        Ok(())
    }

    async fn remove(&self, tx: &mut Tx, key: &str) -> AppResult<()> {
        sqlx::query!("DELETE FROM search.hidden_apps WHERE key = $1", key)
            .execute(conn(tx))
            .await
            .map_err(AppError::internal)?;
        Ok(())
    }
}

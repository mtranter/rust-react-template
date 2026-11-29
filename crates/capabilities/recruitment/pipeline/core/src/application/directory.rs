use super::ApplicationRepository;
use crate::domain::ApplicationId;
use app_error::AppResult;
use async_trait::async_trait;
use pipeline_api::{ApplicationDirectory, ApplicationRef};
use std::sync::Arc;
use uuid::Uuid;

/// Answers other modules from the applications alone, so it needs none of the
/// service's own providers.
pub struct Applications(Arc<dyn ApplicationRepository>);

impl Applications {
    pub fn new(repo: Arc<dyn ApplicationRepository>) -> Self {
        Self(repo)
    }
}

#[async_trait]
impl ApplicationDirectory for Applications {
    async fn application(&self, id: Uuid) -> AppResult<Option<ApplicationRef>> {
        let found = self.0.get(ApplicationId::from_uuid(id)).await?;
        Ok(found.map(|a| {
            let a = a.entity;
            ApplicationRef::new(a.candidate_id(), a.job_id(), a.stage().as_str())
        }))
    }
}

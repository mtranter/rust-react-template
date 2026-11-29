use super::JobService;
use crate::domain::JobId;
use app_error::AppResult;
use async_trait::async_trait;
use jobs_api::JobDirectory;
use std::collections::HashMap;
use uuid::Uuid;

#[async_trait]
impl JobDirectory for JobService {
    async fn client_of(&self, id: Uuid) -> AppResult<Option<Uuid>> {
        let job = self.repo.get(JobId::from_uuid(id)).await?;
        Ok(job.map(|j| j.entity.client_id()))
    }

    async fn titles(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        self.repo.titles(ids).await
    }
}

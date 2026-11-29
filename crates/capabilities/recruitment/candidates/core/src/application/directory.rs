use super::CandidateService;
use crate::domain::CandidateId;
use app_error::AppResult;
use async_trait::async_trait;
use candidates_api::CandidateDirectory;
use std::collections::HashMap;
use uuid::Uuid;

#[async_trait]
impl CandidateDirectory for CandidateService {
    async fn exists(&self, id: Uuid) -> AppResult<bool> {
        Ok(self.repo.get(CandidateId::from_uuid(id)).await?.is_some())
    }

    async fn names(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        self.repo.names(ids).await
    }
}

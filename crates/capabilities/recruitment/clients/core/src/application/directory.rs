use super::ClientService;
use crate::domain::ClientId;
use app_error::AppResult;
use async_trait::async_trait;
use clients_api::ClientDirectory;
use std::collections::HashMap;
use uuid::Uuid;

#[async_trait]
impl ClientDirectory for ClientService {
    async fn fee_basis_points(&self, id: Uuid) -> AppResult<Option<u32>> {
        let client = self.repo.get(ClientId::from_uuid(id)).await?;
        Ok(client.map(|c| c.entity.fee_basis_points()))
    }

    async fn names(&self, ids: &[Uuid]) -> AppResult<HashMap<Uuid, String>> {
        self.repo.names(ids).await
    }
}

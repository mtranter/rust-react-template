use super::{PlacementService, Tx};
use app_authz::Principal;
use app_error::AppResult;
use app_events::EnvelopeOf;
use app_persistence::Handle;
use async_trait::async_trait;
use pipeline_api::events::v1::StageChanged;

/// An application moved to `placed` is placed: its placement is made, as
/// `System`, acting on a fact the pipeline has already decided.
#[async_trait]
impl Handle<StageChanged> for PlacementService {
    async fn handle(&self, tx: &mut Tx, event: EnvelopeOf<StageChanged>) -> AppResult<()> {
        self.place(&Principal::System, tx, &event.data.entity).await
    }
}

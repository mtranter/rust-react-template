use super::{PendingEvent, Version};
use crate::domain::{Placement, PlacementEvent};
use placements_api::events::v1::{self, PlacementTopic};

/// Where the domain's events meet the published contract.
pub(crate) fn pending(
    placement: &Placement,
    version: Version,
    event: PlacementEvent,
) -> PendingEvent {
    let event = match event {
        PlacementEvent::Made => v1::PlacementEvent::Made,
        PlacementEvent::Updated => v1::PlacementEvent::Updated,
    };
    PendingEvent::on::<PlacementTopic>(version, &state(placement), event)
}

pub(crate) fn state(placement: &Placement) -> v1::Placement {
    let terms = placement.terms();
    let follow_up = placement.follow_up();
    v1::Placement {
        id: placement.id().as_uuid(),
        application_id: terms.application_id,
        candidate_id: terms.candidate_id,
        job_id: terms.job_id,
        client_id: terms.client_id,
        salary: terms.salary,
        fee_basis_points: terms.fee_basis_points,
        fee: placement.fee(),
        placed_on: terms.placed_on.to_string(),
        start_date: follow_up.start_date.map(|d| d.to_string()),
        guarantee_days: follow_up.guarantee_days,
        guarantee_ends_on: placement.guarantee_ends_on().map(|d| d.to_string()),
        status: placement.status().as_str().to_string(),
    }
}

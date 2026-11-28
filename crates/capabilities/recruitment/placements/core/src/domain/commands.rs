use super::{PlacementFollowUp, PlacementId, PlacementTerms};

#[derive(Debug, Clone)]
pub struct MakePlacement {
    pub terms: PlacementTerms,
}

#[derive(Debug, Clone)]
pub struct UpdatePlacement {
    pub placement_id: PlacementId,
    pub follow_up: PlacementFollowUp,
}

/// What happened to a [`Placement`](super::Placement), as its transitions decide; the
/// service announces each one as the matching `placements_api` event.
#[must_use]
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum PlacementEvent {
    Made,
    Updated,
}

#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum PlacementError {
    #[error("salary must be positive")]
    SalaryNotPositive,
    #[error("fee must be at most {max} basis points")]
    FeeOutOfRange { max: u32 },
    #[error("guarantee must be at most {max} days")]
    GuaranteeTooLong { max: u32 },
    #[error("start date must not be before the placement was made")]
    StartBeforePlaced,
    #[error("a started placement needs a start date")]
    StartedWithoutStartDate,
}

use crate::domain::PlacementError;
use app_error::AppError;

impl From<PlacementError> for AppError {
    fn from(err: PlacementError) -> Self {
        // Exhaustive on purpose: a new domain error must choose its mapping.
        let path = match err {
            PlacementError::SalaryNotPositive => "salary",
            PlacementError::FeeOutOfRange { .. } => "feeBasisPoints",
            PlacementError::GuaranteeTooLong { .. } => "guaranteeDays",
            PlacementError::StartBeforePlaced => "startDate",
            PlacementError::StartedWithoutStartDate => "startDate",
        };
        AppError::invalid_field(path, err.to_string())
    }
}

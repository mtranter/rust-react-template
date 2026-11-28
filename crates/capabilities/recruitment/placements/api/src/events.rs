//! What `placements` announces (ADR 0012): one topic per aggregate root, each event
//! carrying the root as it now is.

pub mod v1 {
    use serde::{Deserialize, Serialize};
    use uuid::Uuid;

    /// A placement: a candidate placed in a job, the fee the agency earns on it
    /// and its guarantee. Only gains fields, each `#[serde(default)]`. Dates are
    /// `YYYY-MM-DD`.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Placement {
        pub id: Uuid,
        /// `pipeline.application.v1`'s key: at most one placement per application.
        pub application_id: Uuid,
        pub candidate_id: Uuid,
        pub job_id: Uuid,
        pub client_id: Uuid,
        /// Yearly, in whole currency units.
        pub salary: i64,
        /// Of `salary`, as agreed with the client when placed (2000 is 20%).
        pub fee_basis_points: u32,
        /// `salary * fee_basis_points / 10000`, rounded down.
        pub fee: i64,
        pub placed_on: String,
        #[serde(default)]
        pub start_date: Option<String>,
        #[serde(default)]
        pub guarantee_days: u32,
        /// `start_date + guarantee_days`, once there is a start date.
        #[serde(default)]
        pub guarantee_ends_on: Option<String>,
        /// `placed`, `started` or `fell_through`.
        #[serde(default)]
        pub status: String,
    }

    app_events::topic! {
        /// Everything that happens to a placement, keyed by its id.
        pub topic PlacementTopic("placements.placement.v1") {
            source: "/placements",
            retention: app_events::TimeDelta::days(7),
            entity: Placement,
            key: |placement| placement.id.to_string(),
            events: PlacementEvent, PlacementEventKind;
            PlacementMade => Made: "placements.placement_made",
            PlacementUpdated => Updated: "placements.placement_updated",
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn every_event_round_trips() {
            let events = [PlacementEvent::Made, PlacementEvent::Updated];
            for event in &events {
                let (event_type, context) = event.encode().unwrap();
                assert_eq!(&PlacementEvent::decode(event_type, context).unwrap(), event);
            }
            assert_eq!(events.len(), PlacementEventKind::ALL.len());
        }
    }
}

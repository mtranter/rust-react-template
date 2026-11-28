//! What `candidates` announces (ADR 0012): one topic per aggregate root, each event
//! carrying the root as it now is.

pub mod v1 {
    use serde::{Deserialize, Serialize};
    use uuid::Uuid;

    /// A candidate as other modules may know it: everything but the recruiter's
    /// private notes and the audit fields. Only gains fields, each `#[serde(default)]`.
    /// `seniority` is one of `junior`, `mid`, `senior`, `lead`, `principal`;
    /// `remotePreference` one of `onsite`, `hybrid`, `remote`; `status` one of
    /// `active`, `passive`, `placed`, `archived`. `salaryExpectation` is yearly,
    /// in whole currency units.
    #[derive(Debug, Clone, PartialEq, Eq, Serialize, Deserialize)]
    #[serde(rename_all = "camelCase")]
    pub struct Candidate {
        pub id: Uuid,
        pub name: String,
        pub email: Option<String>,
        pub skills: Vec<String>,
        pub seniority: String,
        pub location: String,
        pub remote_preference: String,
        pub salary_expectation: Option<i64>,
        pub status: String,
    }

    app_events::topic! {
        /// Everything that happens to a candidate, keyed by its id.
        pub topic CandidateTopic("candidates.candidate.v1") {
            source: "/candidates",
            retention: app_events::TimeDelta::days(7),
            entity: Candidate,
            key: |candidate| candidate.id.to_string(),
            events: CandidateEvent, CandidateEventKind;
            CandidateRegistered => Registered: "candidates.candidate_registered",
            CandidateUpdated => Updated: "candidates.candidate_updated",
        }
    }

    #[cfg(test)]
    mod tests {
        use super::*;

        #[test]
        fn every_event_round_trips() {
            let events = [CandidateEvent::Registered, CandidateEvent::Updated];
            for event in &events {
                let (event_type, context) = event.encode().unwrap();
                assert_eq!(&CandidateEvent::decode(event_type, context).unwrap(), event);
            }
            assert_eq!(events.len(), CandidateEventKind::ALL.len());
        }
    }
}

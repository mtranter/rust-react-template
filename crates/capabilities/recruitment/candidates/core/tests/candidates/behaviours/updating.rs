use crate::driver::{Candidates, Refusal, announced, profile};
use app_events::EventPayload;
use app_persistence::Version;
use app_test_support::assert_json_matches;
use candidates::seed::{self, CANDIDATE_ID_FIRST};
use candidates_api::events::v1::{self, CandidateUpdated};
use serde_json::json;
use sqlx::PgPool;

fn placed(name: &str) -> serde_json::Value {
    let mut p = profile(name);
    p["status"] = json!("placed");
    p
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn updating_a_candidate_replaces_their_profile_and_advances_the_version(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;

    let updated = candidates
        .update(CANDIDATE_ID_FIRST, 1, &placed("Ada King"))
        .await
        .unwrap();

    assert_json_matches!(updated, "$.name", "Ada King");
    assert_json_matches!(updated, "$.status", "placed");
    assert_json_matches!(updated, "$.version", "2");
    assert_eq!(candidates.get(CANDIDATE_ID_FIRST).await, Ok(updated));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn updating_a_candidate_announces_them_as_they_now_are(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;

    candidates
        .update(CANDIDATE_ID_FIRST, 1, &placed("Ada King"))
        .await
        .unwrap();

    assert_eq!(
        candidates.announced::<CandidateUpdated>().await,
        [(
            Version::from_i64(2),
            EventPayload::new(v1::Candidate {
                name: "Ada King".into(),
                email: Some("new@example.com".into()),
                skills: vec!["Go".into(), "Terraform".into()],
                seniority: "mid".into(),
                location: "Leeds".into(),
                remote_preference: "hybrid".into(),
                salary_expectation: Some(60_000),
                status: "placed".into(),
                ..announced(&seed::first_candidate()).entity
            })
        )]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_update_against_a_stale_version_is_refused_and_changes_nothing(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;
    assert_eq!(
        candidates
            .update(CANDIDATE_ID_FIRST, 99, &placed("X"))
            .await,
        Err(Refusal::Stale)
    );
    assert_eq!(
        candidates
            .update_without_precondition(CANDIDATE_ID_FIRST, &placed("X"))
            .await,
        Err(Refusal::PreconditionRequired)
    );
    assert_eq!(
        candidates.update(CANDIDATE_ID_FIRST, 1, &profile("")).await,
        Err(Refusal::invalid(["name"]))
    );
    assert_eq!(
        candidates.get(CANDIDATE_ID_FIRST).await,
        Ok(seed::first_candidate().into())
    );
    assert!(candidates.announced::<CandidateUpdated>().await.is_empty());
}

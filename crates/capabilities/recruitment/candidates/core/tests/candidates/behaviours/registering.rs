use crate::driver::{Candidates, Refusal, profile};
use app_events::EventPayload;
use app_persistence::Version;
use app_test_support::{assert_json_exists, assert_json_matches};
use candidates_api::events::v1::{self, CandidateRegistered};
use serde_json::json;
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_registered_candidate_is_kept_with_their_profile_normalised(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;

    let registered = candidates
        .register(&profile("  Alan Turing "))
        .await
        .unwrap();

    assert_json_exists!(registered, "$.id");
    assert_json_matches!(registered, "$.name", "Alan Turing");
    assert_json_matches!(registered, "$.skills", json!(["Go", "Terraform"]));
    assert_json_matches!(registered, "$.location", "Leeds");
    assert_json_matches!(registered, "$.seniority", "mid");
    assert_json_matches!(registered, "$.remotePreference", "hybrid");
    assert_json_matches!(registered, "$.salaryExpectation", 60000);
    assert_eq!(candidates.get(registered.id()).await, Ok(registered));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn registering_a_candidate_announces_them_without_their_notes(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;

    let registered = candidates.register(&profile("Alan")).await.unwrap();

    assert_eq!(
        candidates.announced::<CandidateRegistered>().await,
        [(
            Version::FIRST,
            EventPayload::new(v1::Candidate {
                id: registered.id().parse().unwrap(),
                name: "Alan".into(),
                email: Some("new@example.com".into()),
                skills: vec!["Go".into(), "Terraform".into()],
                seniority: "mid".into(),
                location: "Leeds".into(),
                remote_preference: "hybrid".into(),
                salary_expectation: Some(60_000),
                status: "active".into(),
            })
        )]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_invalid_profile_is_refused_at_the_field_at_fault(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;
    let cases = [
        ("name", json!("  ")),
        ("email", json!("not-an-email")),
        ("salaryExpectation", json!(-5)),
    ];
    for (field, value) in cases {
        let mut p = profile("Alan");
        p[field] = value;
        assert_eq!(
            candidates.register(&p).await,
            Err(Refusal::invalid([field]))
        );
    }
    assert_eq!(candidates.list().await.total, 3);
    assert!(
        candidates
            .announced::<CandidateRegistered>()
            .await
            .is_empty()
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_unknown_seniority_is_malformed(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;
    let mut p = profile("Alan");
    p["seniority"] = json!("wizard");
    assert_eq!(candidates.register(&p).await, Err(Refusal::Malformed));
}

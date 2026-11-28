use crate::driver::{Pipeline, Refusal, announced};
use app_events::EventPayload;
use app_persistence::Version;
use app_test_support::assert_json_matches;
use pipeline::seed::{self, APPLICATION_ID_FIRST, APPLICATION_ID_THIRD};
use pipeline_api::events::v1::{self, StageChanged};
use serde_json::json;
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn moving_to_offer_records_the_salary_and_announces_the_change(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;

    let moved = pipeline
        .move_to(
            APPLICATION_ID_FIRST,
            1,
            json!({ "stage": "offer", "salary": 95000 }),
        )
        .await
        .unwrap();

    assert_json_matches!(moved, "$.stage", "offer");
    assert_json_matches!(moved, "$.salary", 95000);
    assert_json_matches!(moved, "$.version", "2");
    assert_eq!(pipeline.get(APPLICATION_ID_FIRST).await, Ok(moved));
    assert_eq!(
        pipeline.announced::<StageChanged>().await,
        [(
            Version::from_i64(2),
            EventPayload::new(v1::Application {
                stage: "offer".into(),
                previous_stage: Some("interviewing".into()),
                salary: Some(95_000),
                ..announced(&seed::first_application(), None)
            })
        )]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn placing_keeps_the_offered_salary_and_is_final(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;

    let placed = pipeline
        .move_to(APPLICATION_ID_THIRD, 1, json!({ "stage": "placed" }))
        .await
        .unwrap();
    assert_json_matches!(placed, "$.salary", 70000);

    assert_eq!(
        pipeline
            .move_to(APPLICATION_ID_THIRD, 2, json!({ "stage": "rejected" }))
            .await,
        Err(Refusal::invalid(["stage"]))
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn moving_to_offer_without_a_salary_is_rejected_and_changes_nothing(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    assert_eq!(
        pipeline
            .move_to(APPLICATION_ID_FIRST, 1, json!({ "stage": "offer" }))
            .await,
        Err(Refusal::invalid(["salary"]))
    );
    assert!(pipeline.announced::<StageChanged>().await.is_empty());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_move_against_a_stale_version_or_without_one_is_refused(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    assert_eq!(
        pipeline
            .move_to(APPLICATION_ID_FIRST, 9, json!({ "stage": "rejected" }))
            .await,
        Err(Refusal::Stale)
    );
    assert_eq!(
        pipeline
            .move_without_precondition(APPLICATION_ID_FIRST, json!({ "stage": "rejected" }))
            .await,
        Err(Refusal::PreconditionRequired)
    );
    assert!(pipeline.announced::<StageChanged>().await.is_empty());
}

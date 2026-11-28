use crate::driver::{Pipeline, Refusal};
use app_events::EventPayload;
use app_persistence::Version;
use app_test_support::{assert_json_exists, assert_json_matches};
use pipeline_api::events::v1::{self, ApplicationCreated};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_created_application_is_kept_with_its_name_trimmed(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;

    let created = pipeline.create("  Third  ").await.unwrap();

    // The id and creation time are generated, so only their presence is known.
    assert_json_exists!(created, "$.id");
    assert_json_exists!(created, "$.createdAt");
    assert_json_matches!(created, "$.name", "Third");
    assert_eq!(pipeline.get(created.id()).await, Ok(created));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn creating_a_application_announces_it(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;

    let created = pipeline.create("Third").await.unwrap();

    assert_eq!(
        pipeline.announced::<ApplicationCreated>().await,
        [(
            Version::FIRST,
            EventPayload::new(v1::Application {
                id: created.id().parse().unwrap(),
                name: "Third".into(),
            })
        )]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_application_needs_a_name(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    assert_eq!(
        pipeline.create("   ").await,
        Err(Refusal::invalid(["name"]))
    );
    assert_eq!(pipeline.list().await.total, 2);
    assert!(pipeline.announced::<ApplicationCreated>().await.is_empty());
}

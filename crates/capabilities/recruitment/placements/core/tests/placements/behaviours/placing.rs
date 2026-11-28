use crate::driver::{CANDIDATE, CLIENT, JOB, OTHER_CLIENT, OTHER_JOB, Placements, application};
use app_persistence::Version;
use app_test_support::assert_json_matches;
use placements_api::events::v1::PlacementMade;
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_placed_application_is_placed_at_its_clients_fee_rate(pool: PgPool) {
    let placements = Placements::seeded(pool).await;

    let application = placements.placed(OTHER_JOB, 60_000).await;

    let placed = placements.of_application(application).await.unwrap();
    assert_json_matches!(placed, "$.clientId", OTHER_CLIENT.to_string());
    assert_json_matches!(placed, "$.clientName", "Globex");
    assert_json_matches!(placed, "$.jobTitle", "Frontend Developer");
    assert_json_matches!(placed, "$.candidateName", "Grace Hopper");
    assert_json_matches!(placed, "$.salary", 60_000);
    assert_json_matches!(placed, "$.feeBasisPoints", 1500);
    assert_json_matches!(placed, "$.fee", 9_000);
    assert_json_matches!(placed, "$.status", "placed");
    assert_json_matches!(placed, "$.guaranteeDays", 90);
    assert_json_matches!(placed, "$.placedOn", "2025-01-02");
    assert_eq!(placements.get(placed.id()).await, Ok(placed));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn placing_announces_the_placement(pool: PgPool) {
    let placements = Placements::seeded(pool).await;

    let application = placements.placed(JOB, 100_000).await;

    let announced = placements.announced::<PlacementMade>().await;
    assert_eq!(announced.len(), 1);
    let (version, payload) = &announced[0];
    assert_eq!(*version, Version::FIRST);
    assert_eq!(payload.entity.application_id, application);
    assert_eq!(payload.entity.client_id, CLIENT);
    assert_eq!(payload.entity.fee, 20_000);
    assert_eq!(payload.entity.status, "placed");
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_application_is_placed_once(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    let id = Uuid::new_v4();
    let placed = application(id, CANDIDATE, JOB, "placed", Some(50_000));

    placements.stage_changed(placed.clone()).await;
    placements.stage_changed(placed).await;
    placements.run_pending_events().await;

    assert_eq!(placements.announced::<PlacementMade>().await.len(), 1);
    assert_eq!(placements.list().await.total, 2);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn moving_to_any_other_stage_places_nothing(pool: PgPool) {
    let placements = Placements::seeded(pool).await;

    for stage in ["offer", "rejected", "interviewing"] {
        placements
            .stage_changed(application(Uuid::new_v4(), CANDIDATE, JOB, stage, Some(1)))
            .await;
    }
    placements.run_pending_events().await;

    assert!(placements.announced::<PlacementMade>().await.is_empty());
    assert_eq!(placements.list().await.total, 1);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_application_for_a_job_not_yet_known_is_not_placed_yet(pool: PgPool) {
    let placements = Placements::seeded(pool).await;

    placements
        .stage_changed(application(
            Uuid::new_v4(),
            CANDIDATE,
            Uuid::new_v4(),
            "placed",
            Some(1),
        ))
        .await;
    placements.run_pending_events().await;

    assert!(placements.announced::<PlacementMade>().await.is_empty());
}

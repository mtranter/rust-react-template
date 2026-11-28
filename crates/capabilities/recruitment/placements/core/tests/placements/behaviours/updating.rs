use crate::driver::{Placements, Refusal};
use app_persistence::Version;
use app_test_support::assert_json_matches;
use placements::seed::PLACEMENT_ID_FIRST;
use placements_api::events::v1::PlacementUpdated;
use serde_json::json;
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_started_placement_has_its_guarantee_end(pool: PgPool) {
    let placements = Placements::seeded(pool).await;

    let started = placements
        .update(
            PLACEMENT_ID_FIRST,
            1,
            json!({ "startDate": "2025-02-01", "guaranteeDays": 60, "status": "started" }),
        )
        .await
        .unwrap();

    assert_json_matches!(started, "$.status", "started");
    assert_json_matches!(started, "$.guaranteeEndsOn", "2025-04-02");
    assert_json_matches!(started, "$.version", "2");
    assert_json_matches!(started, "$.fee", 18_000);
    assert_eq!(placements.get(PLACEMENT_ID_FIRST).await, Ok(started));
    let announced = placements.announced::<PlacementUpdated>().await;
    assert_eq!(announced.len(), 1);
    assert_eq!(announced[0].0, Version::from_i64(2));
    assert_eq!(
        announced[0].1.entity.guarantee_ends_on.as_deref(),
        Some("2025-04-02")
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_update_needs_the_current_version(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    let body = json!({ "guaranteeDays": 30, "status": "placed" });

    assert_eq!(
        placements
            .update_without_precondition(PLACEMENT_ID_FIRST, body.clone())
            .await,
        Err(Refusal::PreconditionRequired)
    );
    placements
        .update(PLACEMENT_ID_FIRST, 1, body.clone())
        .await
        .unwrap();
    assert_eq!(
        placements
            .update(
                PLACEMENT_ID_FIRST,
                1,
                json!({ "guaranteeDays": 45, "status": "placed" })
            )
            .await,
        Err(Refusal::Stale)
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_broken_rule_names_the_input_at_fault(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    let cases = [
        (
            json!({ "guaranteeDays": 90, "status": "started" }),
            "startDate",
        ),
        (
            json!({ "startDate": "2024-12-01", "guaranteeDays": 90, "status": "placed" }),
            "startDate",
        ),
        (
            json!({ "startDate": "soon", "guaranteeDays": 90, "status": "placed" }),
            "startDate",
        ),
        (
            json!({ "guaranteeDays": 400, "status": "placed" }),
            "guaranteeDays",
        ),
    ];
    for (body, path) in cases {
        assert_eq!(
            placements.update(PLACEMENT_ID_FIRST, 1, body).await,
            Err(Refusal::invalid([path]))
        );
    }
    assert!(placements.announced::<PlacementUpdated>().await.is_empty());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_update_changing_nothing_announces_nothing(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    let same = placements
        .update(
            PLACEMENT_ID_FIRST,
            1,
            json!({ "guaranteeDays": 90, "status": "placed" }),
        )
        .await
        .unwrap();
    assert_json_matches!(same, "$.version", "1");
    assert!(placements.announced::<PlacementUpdated>().await.is_empty());
}

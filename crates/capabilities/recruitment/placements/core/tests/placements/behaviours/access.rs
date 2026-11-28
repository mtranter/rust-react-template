use crate::driver::{Placements, Refusal};
use app_authz::Principal;
use app_db::Columns;
use placements::seed::PLACEMENT_ID_FIRST;
use placements::{PlacementColumns, seed};
use placements_api::events::v1::PlacementUpdated;
use serde_json::json;
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn placements_are_refused_to_a_caller_who_is_not_signed_in(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    placements.sign_out();

    assert_eq!(
        placements.get(PLACEMENT_ID_FIRST).await,
        Err(Refusal::NotSignedIn)
    );
    assert_eq!(
        placements
            .update(
                PLACEMENT_ID_FIRST,
                1,
                json!({ "guaranteeDays": 30, "status": "placed" })
            )
            .await,
        Err(Refusal::NotSignedIn)
    );
    assert_eq!(
        placements.revenue(&[]).await.err(),
        Some(Refusal::NotSignedIn)
    );
    assert!(placements.announced::<PlacementUpdated>().await.is_empty());
}

#[test]
fn every_placement_attribute_has_a_column() {
    PlacementColumns::assert_every_attribute_is_mapped();
}

/// Keeps the list's SQL and the in-memory check of one placement from drifting
/// apart, for every action and caller: rerun it after adding a scope or rule.
#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_scoped_query_holds_exactly_the_placements_each_plan_allows(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    let principals = [
        Principal::user("someone", [crate::driver::USER]),
        Principal::user("someone", ["admin"]),
        Principal::user("someone", ["guest"]),
    ];

    app_authz::testing::assert_lists_agree(
        &placements.authorizer(),
        &principals,
        &seed::placements(),
        |placement| placement.id().as_uuid(),
        |scope| placements.ids_where::<PlacementColumns>(scope),
    )
    .await;
}

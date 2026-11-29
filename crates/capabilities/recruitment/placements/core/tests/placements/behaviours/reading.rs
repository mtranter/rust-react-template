use crate::driver::{Placements, Refusal};
use app_test_support::assert_json_matches;
use placements::PlacementId;
use placements::seed::PLACEMENT_ID_FIRST;
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_placement_is_shown_with_its_names_and_fee(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    let placement = placements.get(PLACEMENT_ID_FIRST).await.unwrap();
    assert_json_matches!(placement, "$.candidateName", "Grace Hopper");
    assert_json_matches!(placement, "$.jobTitle", "Senior Rust Engineer");
    assert_json_matches!(placement, "$.clientName", "Acme");
    assert_json_matches!(placement, "$.fee", 18_000);
    assert_json_matches!(placement, "$.placedOn", "2025-01-01");
    assert_json_matches!(placement, "$.version", "1");
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_unknown_or_malformed_placement_is_not_found(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    assert_eq!(
        placements.get(PlacementId::new()).await,
        Err(Refusal::NotFound)
    );
    assert_eq!(placements.get("not-an-id").await, Err(Refusal::NotFound));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_placement_is_found_with_its_names_before_the_copies_catch_up(pool: PgPool) {
    let placements = Placements::added_after_the_seeds(pool).await;
    let placement = placements.get(PLACEMENT_ID_FIRST).await.unwrap();
    assert_json_matches!(placement, "$.candidateName", "Grace Hopper");
    assert_json_matches!(placement, "$.clientName", "Acme");
}

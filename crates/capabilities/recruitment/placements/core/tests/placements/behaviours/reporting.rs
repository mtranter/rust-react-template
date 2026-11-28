use crate::driver::{CLIENT, OTHER_CLIENT, OTHER_JOB, Placements, Refusal};
use app_test_support::assert_json_matches;
use placements::seed::PLACEMENT_ID_FIRST;
use serde_json::json;
use sqlx::PgPool;

fn q(pairs: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    pairs.iter().map(|(k, v)| (*k, v.to_string())).collect()
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn revenue_sums_the_fees_by_month_and_by_client(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    placements.placed(OTHER_JOB, 60_000).await;
    placements.placed(OTHER_JOB, 40_000).await;

    let report = placements.revenue(&[]).await.unwrap();

    assert_json_matches!(report, "$.placements", 3);
    assert_json_matches!(report, "$.revenue", 18_000 + 9_000 + 6_000);
    assert_eq!(
        report["byMonth"],
        json!([{ "month": "2025-01", "placements": 3, "revenue": 33_000 }])
    );
    assert_eq!(
        report["byClient"],
        json!([
            { "clientId": CLIENT.to_string(), "clientName": "Acme", "placements": 1, "revenue": 18_000 },
            { "clientId": OTHER_CLIENT.to_string(), "clientName": "Globex", "placements": 2, "revenue": 15_000 },
        ])
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_placement_fallen_through_earns_nothing(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    placements
        .update(
            PLACEMENT_ID_FIRST,
            1,
            json!({ "guaranteeDays": 90, "status": "fell_through" }),
        )
        .await
        .unwrap();

    let report = placements.revenue(&[]).await.unwrap();
    assert_json_matches!(report, "$.placements", 0);
    assert_json_matches!(report, "$.revenue", 0);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn revenue_is_for_the_period_asked(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    placements.placed(OTHER_JOB, 60_000).await;

    let first_day = placements
        .revenue(&q(&[("from", "2025-01-01"), ("to", "2025-01-01")]))
        .await
        .unwrap();
    assert_json_matches!(first_day, "$.revenue", 18_000);
    assert_eq!(
        placements
            .revenue(&q(&[("from", "2025-02-01"), ("to", "2025-01-01")]))
            .await
            .err(),
        Some(Refusal::invalid(["from"]))
    );
}

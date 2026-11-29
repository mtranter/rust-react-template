use crate::driver::{JOB, OTHER_CLIENT, OTHER_JOB, Placements, Refusal};
use placements::seed::PLACEMENT_ID_FIRST;
use sqlx::PgPool;

fn q(pairs: &[(&'static str, &str)]) -> Vec<(&'static str, String)> {
    pairs.iter().map(|(k, v)| (*k, v.to_string())).collect()
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn placements_are_listed_most_recently_placed_first(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    let application = placements.placed(OTHER_JOB, 60_000).await;
    let made = placements.of_application(application).await.unwrap();

    let page = placements.list().await;
    assert_eq!(page.total, 2);
    assert_eq!(
        page.ids(),
        [made.id().to_string(), PLACEMENT_ID_FIRST.to_string()]
    );
    assert_eq!(page.item(made.id())["jobTitle"], "Frontend Developer");
    assert_eq!(
        page.item(PLACEMENT_ID_FIRST)["jobTitle"],
        "Senior Rust Engineer"
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn placements_can_be_narrowed_and_sorted(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    let application = placements.placed(OTHER_JOB, 60_000).await;
    let made = placements.of_application(application).await.unwrap();
    placements.placed(JOB, 10_000).await;

    let globex = placements
        .list_with(&q(&[("clientId", &OTHER_CLIENT.to_string())]))
        .await
        .unwrap();
    assert_eq!(globex.ids(), [made.id().to_string()]);

    let by_fee = placements.list_with(&q(&[("sort", "-fee")])).await.unwrap();
    assert_eq!(by_fee.ids()[0], PLACEMENT_ID_FIRST.to_string());

    let early = placements
        .list_with(&q(&[("to", "2025-01-01")]))
        .await
        .unwrap();
    assert_eq!(early.ids(), [PLACEMENT_ID_FIRST.to_string()]);

    let fallen = placements
        .list_with(&q(&[("status", "fell_through")]))
        .await
        .unwrap();
    assert_eq!(fallen.total, 0);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_malformed_filter_is_refused(pool: PgPool) {
    let placements = Placements::seeded(pool).await;
    assert_eq!(
        placements
            .list_with(&q(&[("from", "yesterday")]))
            .await
            .err(),
        Some(Refusal::invalid(["from"]))
    );
    assert_eq!(
        placements.list_with(&q(&[("sort", "colour")])).await.err(),
        Some(Refusal::Malformed)
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn the_list_is_unavailable_until_the_copies_catch_up(pool: PgPool) {
    let placements = Placements::added_after_the_seeds(pool).await;
    assert_eq!(
        placements.list_with(&[]).await.err(),
        Some(Refusal::Unavailable)
    );
}

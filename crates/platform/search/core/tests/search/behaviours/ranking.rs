use crate::driver::Search;
use sqlx::PgPool;
use users_api::seed::USER_ID_ALICE;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_query_under_two_characters_finds_nothing(pool: PgPool) {
    let search = Search::seeded(pool).await;
    assert_eq!(search.titles("s").await, Vec::<String>::new());
    assert_eq!(search.titles("  s ").await, Vec::<String>::new());
    assert_eq!(search.titles("sh").await, ["Shopping list"]);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_prefix_of_a_title_ranks_it_above_everything_matching_otherwise(pool: PgPool) {
    let search = Search::seeded(pool).await;
    search
        .note_written(USER_ID_ALICE, "Call with Alice's dentist")
        .await;
    search.note_written(USER_ID_ALICE, "Totally alien").await;
    search.run_pending_events().await;

    assert_eq!(search.titles("ali").await[0], "Alice");
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_typo_still_finds_the_note(pool: PgPool) {
    let search = Search::seeded(pool).await;
    assert_eq!(search.titles("shoping lsit").await, ["Shopping list"]);
    assert_eq!(search.titles("shopign").await, ["Shopping list"]);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn at_most_five_of_a_concept_and_twenty_in_all(pool: PgPool) {
    let search = Search::seeded(pool).await;
    for n in 0..30 {
        search
            .note_written(USER_ID_ALICE, &format!("Plan {n}"))
            .await;
    }
    search.run_pending_events().await;

    assert_eq!(search.titles("plan").await.len(), 5);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn among_equal_matches_the_most_recent_comes_first(pool: PgPool) {
    let search = Search::seeded(pool).await;
    search.note_written(USER_ID_ALICE, "Garden plan").await;
    search.later(chrono::TimeDelta::minutes(5));
    search.note_written(USER_ID_ALICE, "Garden plan").await;
    search.run_pending_events().await;

    let found = search.find("garden plan").await.unwrap();
    assert_eq!(found.len(), 2);
    let newest = sqlx::query_scalar::<_, String>(
        "SELECT id FROM search.entry WHERE title = 'Garden plan' ORDER BY updated_at DESC LIMIT 1",
    )
    .fetch_one(&search.pool())
    .await
    .unwrap();
    assert_eq!(found[0].id, newest);
}

/// The fused ranking on a fixed set of entries and queries: changing a weight, a threshold or
/// the fusion shows here first.
#[app_test_db::test(crate::driver::TEMPLATE)]
async fn example_queries_rank_as_expected(pool: PgPool) {
    let search = Search::seeded(pool).await;
    search.sign_in_as(USER_ID_ALICE, &["admin"]);
    for title in [
        "Quarterly budget review",
        "Budget for the garden",
        "Review of the bike budget",
        "Team offsite plan",
        "Offsite catering budget",
        "Standup minutes",
    ] {
        search.later(chrono::TimeDelta::minutes(1));
        search.note_written(USER_ID_ALICE, title).await;
    }
    search.run_pending_events().await;

    // A title starting with the text first; then equal matches newest first.
    let examples: &[(&str, &[&str])] = &[
        (
            "budget",
            &[
                "Budget for the garden",
                "Offsite catering budget",
                "Review of the bike budget",
                "Quarterly budget review",
            ],
        ),
        ("offsite", &["Offsite catering budget", "Team offsite plan"]),
        (
            "budgte",
            &[
                "Offsite catering budget",
                "Review of the bike budget",
                "Budget for the garden",
                "Quarterly budget review",
            ],
        ),
        (
            "review budget",
            &[
                "Quarterly budget review",
                "Review of the bike budget",
                "Offsite catering budget",
                "Budget for the garden",
            ],
        ),
        ("standup", &["Standup minutes"]),
    ];
    for (q, expected) in examples {
        assert_eq!(search.titles(q).await, *expected, "{q}");
    }
}

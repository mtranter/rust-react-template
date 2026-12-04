use crate::driver::{ALICE, Search};
use sqlx::PgPool;
use uuid::Uuid;

/// A small, fixed corpus, searched as an admin, who sees every note.
async fn corpus(pool: PgPool) -> Search {
    let search = Search::seeded(pool).await;
    let carol = Uuid::from_u128(0xca01);
    search.user(carol, "Alistair Cook", 1).await;
    for (i, title) in [
        "Sales pipeline review",
        "Pipeline repairs",
        "Quarterly sales targets",
        "Kitchen renovation budget",
        "Alien invasion contingency",
        "Retro: what went well",
        "Standup minutes",
        "Q3 hiring plan",
    ]
    .iter()
    .enumerate()
    {
        search
            .note(Uuid::from_u128(0x5000 + i as u128), carol, title, 1)
            .await;
    }
    search.settle().await;
    search
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_prefix_of_a_title_ranks_first(pool: PgPool) {
    let search = Search::seeded(pool).await;
    assert_eq!(search.find("ali").await.titles().first(), Some(&"Alice"));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_exact_title_ranks_first_and_prefixes_above_the_rest(pool: PgPool) {
    let search = corpus(pool).await;
    assert_eq!(
        search.as_admin("pipeline repairs").await.titles().first(),
        Some(&"Pipeline repairs")
    );

    let found = search.as_admin("ali").await;
    let titles = found.titles();
    for prefixed in ["Alice", "Alien invasion contingency", "Alistair Cook"] {
        assert!(titles[..3].contains(&prefixed), "{titles:?}");
    }
}

/// Each query, what must come first, and what else must be found.
#[app_test_db::test(crate::driver::TEMPLATE)]
async fn example_queries_rank_as_expected(pool: PgPool) {
    let search = corpus(pool).await;
    let cases: &[(&str, &str, &[&str])] = &[
        ("sales", "Sales pipeline review", &["Quarterly sales targets"]),
        ("pipeline", "Pipeline repairs", &["Sales pipeline review"]),
        ("renovaton", "Kitchen renovation budget", &[]),
        ("piplene", "Pipeline repairs", &["Sales pipeline review"]),
        ("targets", "Quarterly sales targets", &[]),
        (
            "alistair",
            "Alistair Cook",
            &["Standup minutes", "Q3 hiring plan"],
        ),
        ("shopping", "Shopping list", &["Holiday shopping"]),
    ];
    for (q, first, also) in cases {
        let found = search.as_admin(q).await;
        let titles = found.titles();
        assert_eq!(titles.first(), Some(first), "{q:?} found {titles:?}");
        for t in *also {
            assert!(titles.contains(t), "{q:?} found {titles:?}, not {t:?}");
        }
    }
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn at_most_five_per_concept_and_twenty_in_all(pool: PgPool) {
    let search = Search::seeded(pool).await;
    for i in 0..12u128 {
        search
            .user(Uuid::from_u128(0x7000 + i), &format!("Zed person {i}"), 1)
            .await;
        search
            .note(Uuid::from_u128(0x8000 + i), ALICE, &format!("Zed note {i}"), 1)
            .await;
    }
    search.settle().await;

    let found = search.find("zed").await;
    let count = |concept: &str| found.entries.iter().filter(|e| e.concept == concept).count();
    assert_eq!((count("People"), count("Notes")), (5, 5));
    assert!(found.entries.len() <= search::MAX_RESULTS as usize);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_entry_says_where_to_go(pool: PgPool) {
    let search = Search::seeded(pool).await;
    let found = search.find("shopping list").await;
    let note = &found.entries[0];
    assert_eq!(note.concept, "Notes");
    assert_eq!(note.app, "notes");
    assert_eq!(
        note.route,
        format!("/notes?note={}", notes_api::seed::ALICE_NOTE_ID_SHOPPING_LIST)
    );
}

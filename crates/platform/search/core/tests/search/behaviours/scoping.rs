//! ADR 0004, 0040: a user finds only what the owning screen shows them.

use crate::driver::{ALICE, BOB, Refusal, Search};
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_user_finds_their_own_notes_but_never_another_authors(pool: PgPool) {
    let search = Search::seeded(pool).await;

    assert_eq!(
        search.as_user(ALICE, "shopping").await.unwrap().titles(),
        ["Shopping list"]
    );
    assert!(search.as_user(ALICE, "bike").await.unwrap().entries.is_empty());
    assert_eq!(
        search.as_user(BOB, "bike").await.unwrap().titles(),
        ["Bike repairs"]
    );
    assert!(
        search
            .as_user(BOB, "shopping")
            .await
            .unwrap()
            .entries
            .is_empty()
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_hidden_entry_never_takes_a_place_in_the_results(pool: PgPool) {
    let search = Search::seeded(pool).await;
    for i in 0..30u128 {
        search
            .note(
                Uuid::from_u128(0xb0b0 + i),
                BOB,
                &format!("Shopping run {i}"),
                1,
            )
            .await;
    }
    search.settle().await;

    assert_eq!(
        search.as_user(ALICE, "shopping").await.unwrap().titles(),
        ["Shopping list"]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_admin_finds_every_note(pool: PgPool) {
    let search = Search::seeded(pool).await;
    let found = search.as_admin("shopping").await;
    let mut titles = found.titles();
    titles.sort_unstable();
    assert_eq!(titles, ["Holiday shopping", "Shopping list"]);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn everyone_finds_people(pool: PgPool) {
    let search = Search::seeded(pool).await;
    let found = search.as_user(ALICE, "bob").await.unwrap();
    assert_eq!(found.titles(), ["Bob"]);
    assert_eq!(found.entries[0].concept, "People");
    assert_eq!(found.entries[0].subtitle.as_deref(), Some("bob@example.com"));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_query_under_two_characters_finds_nothing(pool: PgPool) {
    let search = Search::seeded(pool).await;
    assert!(search.find("a").await.entries.is_empty());
    assert!(search.find("  b ").await.entries.is_empty());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_query_is_required(pool: PgPool) {
    let search = Search::seeded(pool).await;
    assert_eq!(search.without_query().await, Some(Refusal::Malformed));
}

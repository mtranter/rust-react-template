use crate::driver::{Refusal, Search};
use notes_api::seed::{ALICE_NOTE_ID_SHOPPING_LIST, BOB_NOTE_ID_BIKE_REPAIRS};
use sqlx::PgPool;
use users_api::seed::{USER_ID_ALICE, USER_ID_BOB};

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn nothing_is_served_until_the_copy_has_caught_up_with_what_was_published_before(
    pool: PgPool,
) {
    let search = Search::added_after_the_seeds(pool, None).await;
    assert_eq!(search.find("shopping").await, Err(Refusal::Unavailable));

    search.run_pending_events().await;

    assert_eq!(search.titles("shopping").await, ["Shopping list"]);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_retitled_note_is_found_by_its_new_title_only(pool: PgPool) {
    let search = Search::seeded(pool).await;

    search
        .note_retitled(ALICE_NOTE_ID_SHOPPING_LIST, USER_ID_ALICE, "Groceries", 2)
        .await;

    assert_eq!(search.titles("groceries").await, ["Groceries"]);
    assert_eq!(search.titles("shopping list").await, Vec::<String>::new());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_deleted_note_is_found_no_more_and_an_older_event_does_not_bring_it_back(pool: PgPool) {
    let search = Search::seeded(pool).await;
    search.sign_in_as(USER_ID_BOB, &[]);

    search
        .note_deleted(BOB_NOTE_ID_BIKE_REPAIRS, USER_ID_BOB, "Bike repairs", 3)
        .await;
    search
        .note_retitled(BOB_NOTE_ID_BIKE_REPAIRS, USER_ID_BOB, "Bike repairs", 2)
        .await;

    assert_eq!(search.titles("bike").await, Vec::<String>::new());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_note_is_found_by_its_authors_name_and_follows_a_rename(pool: PgPool) {
    let search = Search::seeded(pool).await;
    assert!(
        search
            .titles("alice")
            .await
            .contains(&"Shopping list".to_owned())
    );

    search
        .user_renamed(&USER_ID_ALICE, "Alicia", "alice@example.com", 2)
        .await;

    let found = search.titles("alicia").await;
    assert_eq!(found, ["Alicia", "Shopping list"]);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_entry_says_what_it_is_where_it_lives_and_where_to_go(pool: PgPool) {
    let search = Search::seeded(pool).await;
    let found = search.find("shopping list").await.unwrap();
    let note = &found[0];
    assert_eq!(note.id, ALICE_NOTE_ID_SHOPPING_LIST.to_string());
    assert_eq!(note.concept, "Notes");
    assert_eq!(note.app, "notes");
    assert!(note.route.starts_with("/notes"));
}

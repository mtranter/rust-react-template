use crate::driver::{ALICE, Model, Search};
use notes_api::seed::{ALICE_NOTE_ID_SHOPPING_LIST, AUTHOR_ID_UNKNOWN, NOTE_ID_ORPHANED};
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn nothing_is_found_until_the_copy_has_caught_up_with_what_was_published_before(
    pool: PgPool,
) {
    let search = Search::empty(pool, Model::Fake).await;
    search.user(ALICE, "Alice", 1).await;
    search.register().await;

    assert!(search.as_user(ALICE, "alice").await.is_err());

    search.settle().await;
    assert_eq!(search.find("alice").await.titles(), ["Alice"]);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_retitled_note_is_found_by_its_new_title_and_not_its_old_one(pool: PgPool) {
    let search = Search::seeded(pool).await;

    search
        .note(ALICE_NOTE_ID_SHOPPING_LIST, ALICE, "Groceries", 2)
        .await;
    search.settle().await;

    assert_eq!(search.find("groceries").await.titles(), ["Groceries"]);
    assert!(
        !search
            .find("shopping list")
            .await
            .titles()
            .contains(&"Shopping list")
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_older_event_delivered_late_changes_nothing(pool: PgPool) {
    let search = Search::seeded(pool).await;
    search
        .note(ALICE_NOTE_ID_SHOPPING_LIST, ALICE, "Groceries", 3)
        .await;
    search.settle().await;

    search
        .note(ALICE_NOTE_ID_SHOPPING_LIST, ALICE, "Stale title", 2)
        .await;
    search.settle().await;

    assert_eq!(search.find("groceries").await.titles(), ["Groceries"]);
    assert!(search.find("stale title").await.entries.is_empty());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_deleted_note_is_no_longer_found(pool: PgPool) {
    let search = Search::seeded(pool).await;
    assert!(!search.as_admin("holiday").await.entries.is_empty());

    search
        .note_deleted(NOTE_ID_ORPHANED, AUTHOR_ID_UNKNOWN, 2)
        .await;
    search.settle().await;

    assert!(search.as_admin("holiday").await.entries.is_empty());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_note_is_found_by_its_authors_name_as_it_now_is(pool: PgPool) {
    let search = Search::seeded(pool).await;
    assert!(
        search
            .find("alice")
            .await
            .titles()
            .contains(&"Shopping list")
    );

    search.user(ALICE, "Alicia Keys", 2).await;
    search.settle().await;

    assert_eq!(
        search.find("keys").await.titles(),
        ["Alicia Keys", "Shopping list"]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_note_written_before_its_author_registered_finds_them_once_they_have(pool: PgPool) {
    let search = Search::seeded(pool).await;
    let carol = Uuid::from_u128(0xc4);
    search
        .note(Uuid::from_u128(0xc5), carol, "Quarterly plan", 1)
        .await;
    search.settle().await;
    assert!(search.as_admin("carol").await.entries.is_empty());

    search.user(carol, "Carol", 1).await;
    search.settle().await;

    assert!(
        search
            .as_admin("carol")
            .await
            .titles()
            .contains(&"Quarterly plan")
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn entries_of_an_app_the_org_hides_are_found_by_no_one(pool: PgPool) {
    let search = Search::seeded(pool).await;

    search.apps_hidden(&["notes"], 1).await;
    search.settle().await;
    assert!(search.as_admin("shopping").await.entries.is_empty());

    search.apps_hidden(&[], 2).await;
    search.settle().await;
    assert!(!search.as_admin("shopping").await.entries.is_empty());
}

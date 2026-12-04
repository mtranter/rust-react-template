use crate::driver::Search;
use sqlx::PgPool;
use users_api::seed::{USER_ID_ALICE, USER_ID_BOB};

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_user_finds_only_the_notes_their_notes_screen_shows_them(pool: PgPool) {
    let search = Search::seeded(pool).await;

    assert_eq!(search.titles("bike").await, Vec::<String>::new());
    assert_eq!(search.titles("shopping").await, ["Shopping list"]);

    search.sign_in_as(USER_ID_BOB, &[]);
    assert_eq!(search.titles("bike").await, ["Bike repairs"]);
    assert_eq!(search.titles("shopping").await, Vec::<String>::new());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_admin_finds_every_note(pool: PgPool) {
    let search = Search::seeded(pool).await;
    search.sign_in_as(USER_ID_ALICE, &["admin"]);

    assert_eq!(
        search.titles("shopping").await,
        ["Shopping list", "Holiday shopping"]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_hidden_entry_never_takes_a_visible_ones_place(pool: PgPool) {
    let search = Search::seeded(pool).await;
    for n in 0..8 {
        search
            .note_written(USER_ID_BOB, &format!("Bike part {n}"))
            .await;
    }
    search.note_written(USER_ID_ALICE, "Bike lock").await;
    search.run_pending_events().await;

    assert_eq!(search.titles("bike").await, ["Bike lock"]);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn nothing_of_an_app_the_org_hides_is_found(pool: PgPool) {
    let search = Search::seeded(pool).await;

    search.apps_hidden(&["notes"], 1).await;
    assert_eq!(search.titles("shopping").await, Vec::<String>::new());

    search.apps_hidden(&[], 2).await;
    assert_eq!(search.titles("shopping").await, ["Shopping list"]);
}

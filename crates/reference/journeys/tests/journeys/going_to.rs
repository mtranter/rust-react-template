use crate::driver::App;
use sqlx::PgPool;
use users_api::seed::{USER_ID_ALICE, USER_ID_BOB};

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_written_note_is_found_in_the_action_bar_by_its_writer_alone_and_follows_its_title(
    pool: PgPool,
) {
    let app = App::seeded(pool).await;
    let bob = app.as_user(USER_ID_BOB);

    let note = bob
        .write_note("Standup minutes", "who said what")
        .await
        .unwrap();
    assert_eq!(bob.go_to("standup").await, ["Standup minutes"]);
    assert_eq!(
        app.as_user(USER_ID_ALICE).go_to("standup").await,
        Vec::<String>::new()
    );

    bob.edit_note(note.id(), "Retro minutes", "").await.unwrap();
    assert_eq!(bob.go_to("retro").await, ["Retro minutes"]);
    assert_eq!(bob.go_to("standup").await, Vec::<String>::new());
}

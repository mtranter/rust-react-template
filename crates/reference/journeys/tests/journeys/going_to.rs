use crate::driver::App;
use sqlx::PgPool;
use users_api::seed::{USER_ID_ALICE, USER_ID_BOB};

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_written_note_is_found_in_the_action_bar_by_its_writer_alone_and_follows_its_title(
    pool: PgPool,
) {
    let app = App::seeded(pool).await;
    let alice = app.as_user(USER_ID_ALICE);

    let note = alice
        .write_note("Standup minutes", "who said what")
        .await
        .unwrap();
    assert_eq!(
        alice.go_to("standup").await.first().map(String::as_str),
        Some("Standup minutes")
    );
    assert!(
        !app.as_user(USER_ID_BOB)
            .go_to("standup")
            .await
            .contains(&"Standup minutes".to_owned())
    );

    alice
        .edit_note(note.id(), "Retro minutes", "")
        .await
        .unwrap();
    assert_eq!(
        alice.go_to("retro").await.first().map(String::as_str),
        Some("Retro minutes")
    );
    assert!(
        !alice
            .go_to("standup")
            .await
            .contains(&"Standup minutes".to_owned())
    );
}

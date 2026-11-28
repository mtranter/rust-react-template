use crate::driver::{ClientMatchJson, Clients, Refusal};
use clients::seed::{self, CLIENT_ID_FIRST};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn nothing_is_found_until_the_copy_has_caught_up(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    assert_eq!(
        clients.search("first").await.err(),
        Some(Refusal::Unavailable)
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn clients_published_before_the_copy_existed_are_found_by_the_start_of_their_name(
    pool: PgPool,
) {
    let clients = Clients::seeded(pool).await;
    clients.run_pending_events().await;

    let found = clients.search("FIR").await.unwrap();

    assert_eq!(found.items, [ClientMatchJson::from(seed::first_client())]);
    assert_eq!(found.total, 1);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_renamed_client_is_found_by_its_new_name_once_its_event_is_delivered(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    clients.run_pending_events().await;

    clients.rename(CLIENT_ID_FIRST, 1, "Renamed").await.unwrap();
    assert!(clients.search("renamed").await.unwrap().items.is_empty());

    clients.run_pending_events().await;
    assert_eq!(
        clients.search("renamed").await.unwrap().ids(),
        [CLIENT_ID_FIRST.to_string()]
    );
    assert!(clients.search("first").await.unwrap().items.is_empty());
}

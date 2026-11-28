use crate::driver::{Clients, Refusal};
use clients::seed::{CLIENT_ID_FIRST, CLIENT_ID_SECOND};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn clients_are_listed_most_recent_first(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    let page = clients.list().await;
    assert_eq!(page.total, 2);
    assert_eq!(
        page.ids(),
        [CLIENT_ID_SECOND.to_string(), CLIENT_ID_FIRST.to_string()]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn clients_can_be_sorted_by_name(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    let page = clients
        .list_sorted(&["name"])
        .await
        .expect("a known sort key");
    assert_eq!(
        page.ids(),
        [CLIENT_ID_FIRST.to_string(), CLIENT_ID_SECOND.to_string()]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn sorting_by_an_unknown_key_is_malformed(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    assert_eq!(
        clients.list_sorted(&["colour"]).await.err(),
        Some(Refusal::Malformed)
    );
}

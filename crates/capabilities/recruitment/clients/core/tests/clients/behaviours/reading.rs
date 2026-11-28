use crate::driver::{Clients, Refusal};
use clients::ClientId;
use clients::seed::{self, CLIENT_ID_FIRST};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_client_can_be_found_by_its_id(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    assert_eq!(
        clients.get(CLIENT_ID_FIRST).await,
        Ok(seed::first_client().into())
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_unknown_client_is_not_found(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    assert_eq!(clients.get(ClientId::new()).await, Err(Refusal::NotFound));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_malformed_client_id_is_invalid(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    assert_eq!(
        clients.get("not-a-client-id").await,
        Err(Refusal::invalid([]))
    );
}

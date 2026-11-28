use crate::driver::{Clients, Refusal};
use app_authz::Principal;
use app_db::Columns;
use clients::{ClientColumns, seed};
use clients_api::events::v1::ClientCreated;
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn clients_are_refused_to_a_caller_who_is_not_signed_in(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    clients.sign_out();

    assert_eq!(clients.create("Sprocket").await, Err(Refusal::NotSignedIn));
    assert!(clients.announced::<ClientCreated>().await.is_empty());
}

#[test]
fn every_client_attribute_has_a_column() {
    ClientColumns::assert_every_attribute_is_mapped();
}

/// Keeps the list's SQL and the in-memory check of one client from drifting
/// apart, for every action and caller: rerun it after adding a scope or rule.
#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_scoped_query_holds_exactly_the_clients_each_plan_allows(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    let principals = [
        Principal::user("someone", [crate::driver::USER]),
        Principal::user("someone", ["admin"]),
        Principal::user("someone", ["guest"]),
    ];

    app_authz::testing::assert_lists_agree(
        &clients.authorizer(),
        &principals,
        &seed::clients(),
        |client| client.id().as_uuid(),
        |scope| clients.ids_where::<ClientColumns>(scope),
    )
    .await;
}

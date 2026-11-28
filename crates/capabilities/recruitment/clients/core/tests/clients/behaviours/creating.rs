use crate::driver::{Clients, Refusal};
use app_events::EventPayload;
use app_persistence::Version;
use app_test_support::{assert_json_exists, assert_json_matches};
use clients_api::events::v1::{self, ClientCreated};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_created_client_is_kept_with_its_name_trimmed(pool: PgPool) {
    let clients = Clients::seeded(pool).await;

    let created = clients.create("  Third  ").await.unwrap();

    // The id and creation time are generated, so only their presence is known.
    assert_json_exists!(created, "$.id");
    assert_json_exists!(created, "$.createdAt");
    assert_json_matches!(created, "$.name", "Third");
    assert_eq!(clients.get(created.id()).await, Ok(created));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn creating_a_client_announces_it(pool: PgPool) {
    let clients = Clients::seeded(pool).await;

    let created = clients.create("Third").await.unwrap();

    assert_eq!(
        clients.announced::<ClientCreated>().await,
        [(
            Version::FIRST,
            EventPayload::new(v1::Client {
                id: created.id().parse().unwrap(),
                name: "Third".into(),
                industry: None,
                fee_basis_points: 2000,
                status: "prospect".into(),
                owner: None,
                contacts: vec![],
            })
        )]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_client_needs_a_name(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    assert_eq!(clients.create("   ").await, Err(Refusal::invalid(["name"])));
    assert_eq!(clients.list().await.total, 2);
    assert!(clients.announced::<ClientCreated>().await.is_empty());
}

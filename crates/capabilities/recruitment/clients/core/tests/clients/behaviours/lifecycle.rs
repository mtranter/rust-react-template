use crate::driver::{Clients, Refusal};
use app_persistence::Version;
use app_test_support::assert_json_matches;
use clients_api::events::v1::{ClientCreated, ClientUpdated};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_client_can_be_made_and_renamed(pool: PgPool) {
    let clients = Clients::seeded(pool).await;

    let made = clients.create("Sprocket").await.unwrap();
    assert_eq!(clients.get(made.id()).await.as_ref(), Ok(&made));

    let renamed = clients
        .rename(made.id(), made.version(), "Cog")
        .await
        .unwrap();
    assert_json_matches!(renamed, "$.name", "Cog");
    assert_eq!(clients.get(made.id()).await.as_ref(), Ok(&renamed));

    assert_eq!(
        clients.rename(made.id(), made.version(), "Gear").await,
        Err(Refusal::Stale)
    );
    assert_eq!(clients.list().await.item(made.id()), &renamed);

    let versions = [
        clients.announced::<ClientCreated>().await[0].0,
        clients.announced::<ClientUpdated>().await[0].0,
    ];
    assert_eq!(versions, [1, 2].map(Version::from_i64));
}

use crate::driver::{Clients, Refusal, announced};
use app_events::EventPayload;
use app_persistence::Version;
use app_test_support::assert_json_matches;
use clients::seed::{self, CLIENT_ID_FIRST};
use clients_api::events::v1::{self, ClientUpdated};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn renaming_a_client_replaces_its_name_and_advances_its_version(pool: PgPool) {
    let clients = Clients::seeded(pool).await;

    let renamed = clients
        .rename(CLIENT_ID_FIRST, 1, " Renamed ")
        .await
        .unwrap();

    assert_json_matches!(renamed, "$.name", "Renamed");
    assert_json_matches!(renamed, "$.version", "2");
    assert_eq!(clients.get(CLIENT_ID_FIRST).await, Ok(renamed));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn renaming_a_client_announces_it_as_it_now_is(pool: PgPool) {
    let clients = Clients::seeded(pool).await;

    clients.rename(CLIENT_ID_FIRST, 1, "Renamed").await.unwrap();

    assert_eq!(
        clients.announced::<ClientUpdated>().await,
        [(
            Version::from_i64(2),
            EventPayload::new(v1::Client {
                name: "Renamed".into(),
                ..announced(&seed::first_client()).entity
            })
        )]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_rename_without_a_name_is_rejected_and_changes_nothing(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    assert_eq!(
        clients.rename(CLIENT_ID_FIRST, 1, "").await,
        Err(Refusal::invalid(["name"]))
    );
    assert_eq!(
        clients.get(CLIENT_ID_FIRST).await,
        Ok(seed::first_client().into())
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_rename_against_a_stale_version_is_refused_and_changes_nothing(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    assert_eq!(
        clients.rename(CLIENT_ID_FIRST, 99, "Renamed").await,
        Err(Refusal::Stale)
    );
    assert_eq!(
        clients.get(CLIENT_ID_FIRST).await,
        Ok(seed::first_client().into())
    );
    assert!(clients.announced::<ClientUpdated>().await.is_empty());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_rename_without_a_precondition_is_refused_and_changes_nothing(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    assert_eq!(
        clients
            .rename_without_precondition(CLIENT_ID_FIRST, "Renamed")
            .await,
        Err(Refusal::PreconditionRequired)
    );
    assert_eq!(
        clients.get(CLIENT_ID_FIRST).await,
        Ok(seed::first_client().into())
    );
}

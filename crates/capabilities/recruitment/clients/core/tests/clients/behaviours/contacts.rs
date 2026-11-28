use crate::driver::{Clients, Refusal};
use app_test_support::assert_json_matches;
use clients_api::events::v1::ClientUpdated;
use serde_json::json;
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_client_keeps_its_terms_status_owner_and_contacts(pool: PgPool) {
    let clients = Clients::seeded(pool).await;

    let created = clients
        .create_with(json!({
            "name": "Acme",
            "feeBasisPoints": 2250,
            "status": "active",
            "owner": "recruiter-1",
            "contacts": [{ "name": "Ann", "title": "CTO", "email": "ann@acme.io" }],
        }))
        .await
        .unwrap();

    assert_json_matches!(created, "$.feeBasisPoints", 2250);
    assert_json_matches!(created, "$.status", "active");
    assert_json_matches!(created, "$.owner", "recruiter-1");
    assert_json_matches!(created, "$.contacts[0].title", "CTO");
    assert_eq!(clients.get(created.id()).await, Ok(created));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_update_keeps_a_contact_by_its_id_and_announces_it(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    let created = clients
        .create_with(json!({
            "name": "Acme", "feeBasisPoints": 2000,
            "contacts": [{ "name": "Ann" }],
        }))
        .await
        .unwrap();
    let ann = created["contacts"][0]["id"].clone();

    let updated = clients
        .update(
            created.id(),
            1,
            json!({
                "name": "Acme", "feeBasisPoints": 2000, "status": "dormant",
                "contacts": [{ "id": ann, "name": "Ann B" }, { "name": "Bob" }],
            }),
        )
        .await
        .unwrap();

    assert_eq!(updated["contacts"][0]["id"], ann);
    assert_json_matches!(updated, "$.contacts[1].name", "Bob");
    let announced = clients.announced::<ClientUpdated>().await;
    assert_eq!(announced[0].1.entity.status, "dormant");
    assert_eq!(announced[0].1.entity.contacts.len(), 2);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn bad_fees_and_contacts_are_refused_by_field(pool: PgPool) {
    let clients = Clients::seeded(pool).await;
    assert_eq!(
        clients
            .create_with(json!({ "name": "Acme", "feeBasisPoints": 10001 }))
            .await,
        Err(Refusal::invalid(["feeBasisPoints"]))
    );
    assert_eq!(
        clients
            .create_with(json!({
                "name": "Acme", "feeBasisPoints": 2000,
                "contacts": [{ "name": "Ann", "email": "nope" }],
            }))
            .await,
        Err(Refusal::invalid(["contacts[0].email"]))
    );
}

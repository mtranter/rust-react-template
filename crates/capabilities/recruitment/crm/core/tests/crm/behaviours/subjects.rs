use crate::driver::{Crm, candidate, contact};
use app_test_support::assert_json_matches;
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_new_candidate_is_found_only_once_delivered(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    crm.candidate_registered(Uuid::new_v4(), "Ada").await;
    assert_eq!(
        crm.list("subjects", &[("name", "a")]).await.unwrap().total,
        0
    );
    crm.run_pending_events().await;
    assert_eq!(
        crm.list("subjects", &[("name", "a")]).await.unwrap().total,
        1
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn candidates_clients_and_contacts_are_found_by_name(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let ada = Uuid::new_v4();
    let acme = Uuid::new_v4();
    let alan = Uuid::new_v4();
    crm.candidate_registered(ada, "Ada Lovelace").await;
    crm.client_announced(1, acme, "Acme", &[(alan, "Alan Hiring")])
        .await;
    crm.run_pending_events().await;

    let found = crm.list("subjects", &[("name", "a")]).await.unwrap();
    assert_eq!(found.total, 3);
    assert_json_matches!(found.item(alan), "$.clientName", "Acme");
    let only = crm
        .list("subjects", &[("name", "a"), ("kind", "candidate")])
        .await
        .unwrap();
    assert_eq!(only.ids(), [ada.to_string()]);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_activity_shows_its_subjects_name_as_the_copy_now_has_it(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let acme = Uuid::new_v4();
    let alan = Uuid::new_v4();
    let ada = Uuid::new_v4();
    let on_ada = crm.log_call(candidate(ada), "Hi").await.unwrap();
    let on_alan = crm.log_call(contact(alan, acme), "Hi").await.unwrap();
    assert_eq!(on_ada["subject"]["name"], serde_json::Value::Null);

    crm.candidate_registered(ada, "Ada").await;
    crm.client_announced(1, acme, "Acme", &[(alan, "Alan")])
        .await;
    crm.run_pending_events().await;
    let alan_path = format!("activities/{}", on_alan.id());
    let shown = crm.get(&alan_path).await.unwrap();
    assert_json_matches!(shown, "$.subject.name", "Alan");
    assert_json_matches!(shown, "$.subject.clientName", "Acme");
    assert_json_matches!(
        crm.get(format!("activities/{}", on_ada.id()))
            .await
            .unwrap(),
        "$.subject.name",
        "Ada"
    );

    crm.client_announced(2, acme, "Acme Ltd", &[]).await;
    crm.run_pending_events().await;
    let shown = crm.get(&alan_path).await.unwrap();
    assert_eq!(shown["subject"]["name"], serde_json::Value::Null);
    assert_json_matches!(shown, "$.subject.clientName", "Acme Ltd");
}

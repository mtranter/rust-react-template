use crate::driver::{Crm, ME, Refusal, candidate, contact};
use app_persistence::Version;
use app_test_support::assert_json_matches;
use crm::seed;
use crm_api::events::v1::{self, ActivityDeleted, ActivityEdited, ActivityLogged};
use serde_json::json;
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_call_is_logged_by_the_caller_and_announced(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let who = Uuid::new_v4();

    let logged = crm.log_call(candidate(who), "  Intro call ").await.unwrap();

    assert_json_matches!(logged, "$.summary", "Intro call");
    assert_json_matches!(logged, "$.loggedBy", ME);
    assert_json_matches!(logged, "$.kind", "call");
    assert_eq!(
        crm.get(format!("activities/{}", logged.id()))
            .await
            .as_ref(),
        Ok(&logged)
    );
    let announced = crm.announced::<ActivityLogged>().await;
    assert_eq!(announced.len(), 1);
    assert_eq!(announced[0].0, Version::FIRST);
    assert_eq!(
        announced[0].1.entity.subject,
        v1::Subject {
            kind: "candidate".into(),
            id: who,
            client_id: None
        }
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_activity_needs_a_summary_and_a_contact_its_client(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    assert_eq!(
        crm.log_call(candidate(Uuid::new_v4()), " ").await,
        Err(Refusal::invalid(["summary"]))
    );
    assert_eq!(
        crm.log_call(
            json!({ "kind": "contact", "id": Uuid::new_v4().to_string() }),
            "Hi"
        )
        .await,
        Err(Refusal::invalid(["subject.clientId"]))
    );
    assert!(crm.announced::<ActivityLogged>().await.is_empty());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn the_timeline_is_filtered_by_subject_or_by_client_with_its_contacts(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let client = Uuid::new_v4();
    let person = Uuid::new_v4();
    let on_contact = crm.log_call(contact(person, client), "Chat").await.unwrap();
    let on_client = crm
        .log_call(
            json!({ "kind": "client", "id": client.to_string() }),
            "Pitch",
        )
        .await
        .unwrap();

    let all = crm.list("activities", &[]).await.unwrap();
    assert_eq!(all.total, 4);
    let theirs = crm
        .list("activities", &[("clientId", &client.to_string())])
        .await
        .unwrap();
    assert_eq!(theirs.total, 2);
    assert_eq!(
        theirs
            .ids()
            .iter()
            .collect::<std::collections::BTreeSet<_>>(),
        [on_contact.id().to_string(), on_client.id().to_string()]
            .iter()
            .collect()
    );
    let first = seed::candidate();
    let one = crm
        .list(
            "activities",
            &[
                ("subjectKind", "candidate"),
                ("subjectId", &first.id().to_string()),
            ],
        )
        .await
        .unwrap();
    assert_eq!(one.ids(), [seed::ACTIVITY_ID_FIRST.to_string()]);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_activity_is_edited_and_deleted_under_its_version(pool: PgPool) {
    let crm = Crm::seeded(pool).await;
    let path = format!("activities/{}", seed::ACTIVITY_ID_FIRST);
    let body = json!({ "kind": "email", "summary": "Sent spec" });

    assert_eq!(
        crm.put_without_precondition(&path, body.clone()).await,
        Err(Refusal::PreconditionRequired)
    );
    let edited = crm.put(&path, 1, body.clone()).await.unwrap();
    assert_json_matches!(edited, "$.kind", "email");
    assert_json_matches!(edited, "$.version", "2");
    assert_eq!(crm.put(&path, 1, body).await, Err(Refusal::Stale));
    assert_eq!(
        crm.announced::<ActivityEdited>().await[0].0,
        Version::from_i64(2)
    );

    assert_eq!(crm.delete(&path, 1).await, Err(Refusal::Stale));
    crm.delete(&path, 2).await.unwrap();
    assert_eq!(crm.get(&path).await, Err(Refusal::NotFound));
    assert_eq!(
        crm.announced::<ActivityDeleted>().await[0].0,
        Version::from_i64(3)
    );
}

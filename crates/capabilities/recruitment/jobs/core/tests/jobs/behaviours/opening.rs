use crate::driver::{CLIENT_NAME_FIRST, Jobs, Refusal, job_request};
use app_persistence::Version;
use app_test_support::{assert_json_exists, assert_json_matches};
use jobs::seed::CLIENT_ID_FIRST;
use jobs_api::events::v1::JobOpened;
use serde_json::json;
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_opened_job_is_kept_open_with_its_skills_deduplicated(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    jobs.run_pending_events().await;

    let opened = jobs
        .open(job_request(CLIENT_ID_FIRST, "  Platform Engineer "))
        .await
        .unwrap();

    assert_json_exists!(opened, "$.id");
    assert_json_matches!(opened, "$.title", "Platform Engineer");
    assert_json_matches!(opened, "$.status", "open");
    assert_json_matches!(opened, "$.workplace", "onsite");
    assert_json_matches!(opened, "$.clientName", CLIENT_NAME_FIRST);
    assert_json_matches!(opened, "$.requiredSkills", json!(["Go", "Kubernetes"]));
    assert_eq!(jobs.get(opened.id()).await, Ok(opened));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn opening_a_job_announces_it(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;

    let opened = jobs
        .open(job_request(CLIENT_ID_FIRST, "Platform Engineer"))
        .await
        .unwrap();

    let found = jobs.announced::<JobOpened>().await;
    assert_eq!(found.len(), 1);
    assert_eq!(found[0].0, Version::FIRST);
    assert_eq!(found[0].1.entity.id.to_string(), opened.id());
    assert_eq!(found[0].1.entity.status, "open");
    assert_eq!(found[0].1.entity.required_skills, ["Go", "Kubernetes"]);
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_job_needs_a_title_and_a_sane_salary_band(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;

    assert_eq!(
        jobs.open(job_request(CLIENT_ID_FIRST, "  ")).await,
        Err(Refusal::invalid(["title"]))
    );
    let mut inverted = job_request(CLIENT_ID_FIRST, "Engineer");
    inverted["salaryMin"] = json!(100);
    inverted["salaryMax"] = json!(50);
    assert_eq!(
        jobs.open(inverted).await,
        Err(Refusal::invalid(["salaryMin"]))
    );
    let mut no_client = job_request(CLIENT_ID_FIRST, "Engineer");
    no_client["clientId"] = json!("nope");
    assert_eq!(
        jobs.open(no_client).await,
        Err(Refusal::invalid(["clientId"]))
    );
    assert!(jobs.announced::<JobOpened>().await.is_empty());
}

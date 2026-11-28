use crate::driver::{Jobs, Refusal};
use app_authz::Principal;
use app_db::Columns;
use jobs::{JobColumns, seed};
use jobs_api::events::v1::JobOpened;
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn jobs_are_refused_to_a_caller_who_is_not_signed_in(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    jobs.sign_out();

    assert_eq!(
        jobs.open(crate::driver::job_request(
            seed::CLIENT_ID_FIRST,
            "Sprocket"
        ))
        .await,
        Err(Refusal::NotSignedIn)
    );
    assert!(jobs.announced::<JobOpened>().await.is_empty());
}

#[test]
fn every_job_attribute_has_a_column() {
    JobColumns::assert_every_attribute_is_mapped();
}

/// Keeps the list's SQL and the in-memory check of one job from drifting
/// apart, for every action and caller: rerun it after adding a scope or rule.
#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_scoped_query_holds_exactly_the_jobs_each_plan_allows(pool: PgPool) {
    let jobs = Jobs::seeded(pool).await;
    let principals = [
        Principal::user("someone", [crate::driver::USER]),
        Principal::user("someone", ["admin"]),
        Principal::user("someone", ["guest"]),
    ];

    app_authz::testing::assert_lists_agree(
        &jobs.authorizer(),
        &principals,
        &seed::jobs(),
        |job| job.id().as_uuid(),
        |scope| jobs.ids_where::<JobColumns>(scope),
    )
    .await;
}

use crate::driver::{Pipeline, Refusal};
use app_authz::Principal;
use app_db::Columns;
use pipeline::{ApplicationColumns, seed};
use pipeline_api::events::v1::ApplicationCreated;
use serde_json::json;
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn applications_are_refused_to_a_caller_who_is_not_signed_in(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    pipeline.sign_out();

    assert_eq!(
        pipeline
            .create(json!({
                "candidateId": seed::CANDIDATE_ID_SECOND.to_string(),
                "jobId": seed::JOB_ID_SECOND.to_string(),
            }))
            .await,
        Err(Refusal::NotSignedIn)
    );
    assert!(pipeline.announced::<ApplicationCreated>().await.is_empty());
}

#[test]
fn every_application_attribute_has_a_column() {
    ApplicationColumns::assert_every_attribute_is_mapped();
}

/// Keeps the list's SQL and the in-memory check of one application from
/// drifting apart, for every action and caller: rerun it after adding a scope.
#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_scoped_query_holds_exactly_the_applications_each_plan_allows(pool: PgPool) {
    let pipeline = Pipeline::seeded(pool).await;
    let principals = [
        Principal::user("someone", [crate::driver::USER]),
        Principal::user("someone", ["admin"]),
        Principal::user("someone", ["guest"]),
    ];

    app_authz::testing::assert_lists_agree(
        &pipeline.authorizer(),
        &principals,
        &seed::applications(),
        |a| a.id().as_uuid(),
        |scope| pipeline.ids_where::<ApplicationColumns>(scope),
    )
    .await;
}

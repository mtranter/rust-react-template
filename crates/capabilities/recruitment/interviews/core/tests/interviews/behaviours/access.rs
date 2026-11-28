use crate::driver::{Interviews, Refusal, schedule_request};
use app_authz::Principal;
use app_db::Columns;
use interviews::{InterviewColumns, seed};
use interviews_api::events::v1::InterviewScheduled;
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn interviews_are_refused_to_a_caller_who_is_not_signed_in(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    interviews.run_pending_events().await;
    interviews.sign_out();

    assert_eq!(
        interviews
            .schedule(schedule_request(
                seed::APPLICATION_FIRST,
                "video",
                "2026-12-01T10:00:00Z"
            ))
            .await,
        Err(Refusal::NotSignedIn)
    );
    assert!(
        interviews
            .announced::<InterviewScheduled>()
            .await
            .is_empty()
    );
}

#[test]
fn every_interview_attribute_has_a_column() {
    InterviewColumns::assert_every_attribute_is_mapped();
}

/// Keeps the list's SQL and the in-memory check of one interview from drifting
/// apart, for every action and caller: rerun it after adding a scope or rule.
#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_scoped_query_holds_exactly_the_interviews_each_plan_allows(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    let principals = [
        Principal::user("someone", [crate::driver::USER]),
        Principal::user("someone", ["admin"]),
        Principal::user("someone", ["guest"]),
    ];

    app_authz::testing::assert_lists_agree(
        &interviews.authorizer(),
        &principals,
        &seed::interviews(),
        |interview| interview.id().as_uuid(),
        |scope| interviews.ids_where::<InterviewColumns>(scope),
    )
    .await;
}

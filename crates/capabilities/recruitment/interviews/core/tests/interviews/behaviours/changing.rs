use crate::driver::{Interviews, Refusal, slot};
use app_persistence::Version;
use app_test_support::assert_json_matches;
use interviews::seed::{INTERVIEW_ID_FIRST, INTERVIEW_ID_SECOND};
use interviews_api::events::v1::{
    InterviewCancelled, InterviewOutcomeRecorded, InterviewRescheduled,
};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_scheduled_interview_can_be_moved(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    let moved = interviews
        .reschedule(
            INTERVIEW_ID_SECOND,
            1,
            slot("onsite", "2026-12-05T09:30:00Z"),
        )
        .await
        .unwrap();
    assert_json_matches!(moved, "$.kind", "onsite");
    assert_json_matches!(moved, "$.version", "2");
    let announced = interviews.announced::<InterviewRescheduled>().await;
    assert_eq!(announced.len(), 1);
    assert_eq!(announced[0].0, Version::FIRST.next());
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_change_needs_the_current_version(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    assert_eq!(
        interviews
            .reschedule_without_precondition(
                INTERVIEW_ID_SECOND,
                slot("onsite", "2026-12-05T09:30:00Z")
            )
            .await,
        Err(Refusal::PreconditionRequired)
    );
    assert_eq!(
        interviews.cancel(INTERVIEW_ID_SECOND, 7).await,
        Err(Refusal::Stale)
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_cancelled_interview_stays_cancelled(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    let cancelled = interviews.cancel(INTERVIEW_ID_SECOND, 1).await.unwrap();
    assert_json_matches!(cancelled, "$.status", "cancelled");
    assert_eq!(interviews.announced::<InterviewCancelled>().await.len(), 1);
    assert_eq!(
        interviews.cancel(INTERVIEW_ID_SECOND, 2).await,
        Err(Refusal::Conflict)
    );
    assert_eq!(
        interviews
            .record_outcome(INTERVIEW_ID_SECOND, 2, "passed", "")
            .await,
        Err(Refusal::Conflict)
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_outcome_completes_the_interview_and_keeps_feedback_private(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    let done = interviews
        .record_outcome(INTERVIEW_ID_SECOND, 1, "rejected", "  Not enough Rust.  ")
        .await
        .unwrap();
    assert_json_matches!(done, "$.status", "completed");
    assert_json_matches!(done, "$.outcome", "rejected");
    assert_json_matches!(done, "$.feedback", "Not enough Rust.");
    let announced = interviews.announced::<InterviewOutcomeRecorded>().await;
    assert_eq!(announced.len(), 1);
    let published = serde_json::to_value(&announced[0].1).unwrap();
    assert!(!published.to_string().contains("Rust"));
    assert_eq!(
        interviews
            .reschedule(
                INTERVIEW_ID_SECOND,
                2,
                slot("onsite", "2026-12-05T09:30:00Z")
            )
            .await,
        Err(Refusal::Conflict)
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_recorded_outcome_can_be_corrected(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    let corrected = interviews
        .record_outcome(INTERVIEW_ID_FIRST, 1, "on_hold", "Waiting on references")
        .await
        .unwrap();
    assert_json_matches!(corrected, "$.outcome", "on_hold");
}

use crate::driver::{
    CANDIDATE_NAME_FIRST, CANDIDATE_SECOND, Interviews, JOB_TITLE, Refusal, schedule_request,
};
use app_events::EventPayload;
use app_persistence::Version;
use app_test_support::{assert_json_exists, assert_json_matches};
use interviews::seed::{APPLICATION_FIRST, APPLICATION_SECOND};
use interviews_api::events::v1::{self, InterviewScheduled};
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_scheduled_interview_is_kept_with_its_candidate_and_job(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    interviews.run_pending_events().await;

    let scheduled = interviews
        .schedule(schedule_request(
            APPLICATION_FIRST,
            "technical",
            "2026-12-01T10:00:00Z",
        ))
        .await
        .unwrap();

    assert_json_exists!(scheduled, "$.id");
    assert_json_matches!(scheduled, "$.status", "scheduled");
    assert_json_matches!(scheduled, "$.candidateName", CANDIDATE_NAME_FIRST);
    assert_json_matches!(scheduled, "$.jobTitle", JOB_TITLE);
    assert_json_matches!(scheduled, "$.interviewers[0]", "Grace Hopper");
    assert_eq!(interviews.get(scheduled.id()).await, Ok(scheduled));
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn scheduling_announces_it_without_feedback(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    interviews.run_pending_events().await;

    let scheduled = interviews
        .schedule(schedule_request(
            APPLICATION_FIRST,
            "video",
            "2026-12-01T10:00:00Z",
        ))
        .await
        .unwrap();

    assert_eq!(
        interviews.announced::<InterviewScheduled>().await,
        [(
            Version::FIRST,
            EventPayload::new(v1::Interview {
                id: scheduled.id().parse().unwrap(),
                application_id: APPLICATION_FIRST,
                kind: "video".into(),
                scheduled_at: "2026-12-01T10:00:00Z".parse().unwrap(),
                duration_minutes: 60,
                interviewers: vec!["Grace Hopper".into(), "Linus".into()],
                status: "scheduled".into(),
                outcome: None,
            })
        )]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_unknown_application_is_refused(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    interviews.run_pending_events().await;
    assert_eq!(
        interviews
            .schedule(schedule_request(
                Uuid::new_v4(),
                "video",
                "2026-12-01T10:00:00Z"
            ))
            .await,
        Err(Refusal::invalid(["applicationId"]))
    );
    assert!(
        interviews
            .announced::<InterviewScheduled>()
            .await
            .is_empty()
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_rejected_application_is_not_interviewed(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    interviews
        .application_moved(
            APPLICATION_SECOND,
            CANDIDATE_SECOND,
            "rejected",
            Version::FIRST.next(),
        )
        .await;
    interviews.run_pending_events().await;
    assert_eq!(
        interviews
            .schedule(schedule_request(
                APPLICATION_SECOND,
                "video",
                "2026-12-01T10:00:00Z"
            ))
            .await,
        Err(Refusal::invalid(["applicationId"]))
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_slot_is_validated(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    interviews.run_pending_events().await;
    let mut body = schedule_request(APPLICATION_FIRST, "video", "2026-12-01T10:00:00Z");
    body["durationMinutes"] = 0.into();
    assert_eq!(
        interviews.schedule(body).await,
        Err(Refusal::invalid(["durationMinutes"]))
    );
    let body = schedule_request(APPLICATION_FIRST, "video", "tomorrow");
    assert_eq!(
        interviews.schedule(body).await,
        Err(Refusal::invalid(["scheduledAt"]))
    );
    let body = schedule_request(APPLICATION_FIRST, "coffee", "2026-12-01T10:00:00Z");
    assert_eq!(interviews.schedule(body).await, Err(Refusal::Malformed));
}

use crate::driver::{CANDIDATE_FIRST, Interviews, JOB, Refusal};
use interviews::seed::{APPLICATION_SECOND, INTERVIEW_ID_FIRST, INTERVIEW_ID_SECOND};
use sqlx::PgPool;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn the_list_is_unavailable_until_the_copies_catch_up(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    assert_eq!(
        interviews.list_where(&[]).await.err(),
        Some(Refusal::Unavailable)
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn interviews_are_listed_soonest_first(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    interviews.run_pending_events().await;
    let page = interviews.list().await;
    assert_eq!(page.total, 2);
    assert_eq!(
        page.ids(),
        [
            INTERVIEW_ID_FIRST.to_string(),
            INTERVIEW_ID_SECOND.to_string()
        ]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn interviews_can_be_sorted_by_candidate_name(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    interviews.run_pending_events().await;
    let page = interviews
        .list_where(&[("sort", "-candidateName")])
        .await
        .unwrap();
    assert_eq!(
        page.ids(),
        [
            INTERVIEW_ID_SECOND.to_string(),
            INTERVIEW_ID_FIRST.to_string()
        ]
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn interviews_can_be_narrowed(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    interviews.run_pending_events().await;
    let by = |q: Vec<(&'static str, String)>| {
        let interviews = &interviews;
        async move {
            let q: Vec<(&str, &str)> = q.iter().map(|(k, v)| (*k, v.as_str())).collect();
            interviews.list_where(&q).await.unwrap().ids()
        }
    };
    assert_eq!(
        by(vec![("candidateId", CANDIDATE_FIRST.to_string())]).await,
        [INTERVIEW_ID_FIRST.to_string()]
    );
    assert_eq!(
        by(vec![("applicationId", APPLICATION_SECOND.to_string())]).await,
        [INTERVIEW_ID_SECOND.to_string()]
    );
    assert_eq!(by(vec![("jobId", JOB.to_string())]).await.len(), 2);
    assert_eq!(
        by(vec![("status", "scheduled".into())]).await,
        [INTERVIEW_ID_SECOND.to_string()]
    );
    assert!(
        by(vec![("from", "2100-01-01T00:00:00Z".into())])
            .await
            .is_empty()
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn sorting_by_an_unknown_key_is_malformed(pool: PgPool) {
    let interviews = Interviews::seeded(pool).await;
    assert_eq!(
        interviews.list_where(&[("sort", "colour")]).await.err(),
        Some(Refusal::Malformed)
    );
}

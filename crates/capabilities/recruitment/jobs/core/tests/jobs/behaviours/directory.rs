use crate::driver::seeded_directory;
use jobs::seed::{CLIENT_ID_FIRST, JOB_ID_FIRST};
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_jobs_client_is_given_and_an_unknown_job_has_none(pool: PgPool) {
    let directory = seeded_directory(pool).await;
    assert_eq!(
        directory
            .client_of(JOB_ID_FIRST.as_uuid())
            .await
            .expect("lookup succeeds"),
        Some(CLIENT_ID_FIRST)
    );
    assert_eq!(
        directory
            .client_of(Uuid::new_v4())
            .await
            .expect("lookup succeeds"),
        None
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn titles_are_given_for_the_known_ids_only(pool: PgPool) {
    let directory = seeded_directory(pool).await;
    let titles = directory
        .titles(&[JOB_ID_FIRST.as_uuid(), Uuid::new_v4()])
        .await
        .expect("lookup succeeds");
    assert_eq!(titles.len(), 1);
    assert_eq!(titles[&JOB_ID_FIRST.as_uuid()], "Senior Rust Engineer");
}

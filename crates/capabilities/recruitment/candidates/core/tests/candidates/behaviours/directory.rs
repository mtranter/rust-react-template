use crate::driver::seeded_directory;
use candidates::seed::{CANDIDATE_ID_FIRST, CANDIDATE_ID_SECOND};
use sqlx::PgPool;
use uuid::Uuid;

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_registered_candidate_exists_and_an_unknown_one_does_not(pool: PgPool) {
    let directory = seeded_directory(pool).await;
    assert!(
        directory
            .exists(CANDIDATE_ID_FIRST.as_uuid())
            .await
            .expect("lookup succeeds")
    );
    assert!(
        !directory
            .exists(Uuid::new_v4())
            .await
            .expect("lookup succeeds")
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn names_are_given_for_the_known_ids_only(pool: PgPool) {
    let directory = seeded_directory(pool).await;
    let unknown = Uuid::new_v4();
    let names = directory
        .names(&[
            CANDIDATE_ID_FIRST.as_uuid(),
            CANDIDATE_ID_SECOND.as_uuid(),
            unknown,
        ])
        .await
        .expect("lookup succeeds");
    assert_eq!(names.len(), 2);
    assert_eq!(names[&CANDIDATE_ID_FIRST.as_uuid()], "Ada Lovelace");
    assert_eq!(names[&CANDIDATE_ID_SECOND.as_uuid()], "Grace Hopper");
}

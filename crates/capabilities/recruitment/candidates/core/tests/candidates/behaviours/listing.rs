use crate::driver::{Candidates, Refusal};
use candidates::seed::{CANDIDATE_ID_FIRST, CANDIDATE_ID_SECOND, CANDIDATE_ID_THIRD};
use sqlx::PgPool;

type Query<'a> = &'a [(&'a str, &'a str)];

fn ids(list: &[impl ToString]) -> Vec<String> {
    list.iter().map(ToString::to_string).collect()
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn candidates_are_listed_most_recent_first(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;
    let page = candidates.list().await;
    assert_eq!(page.total, 3);
    assert_eq!(
        page.ids(),
        ids(&[CANDIDATE_ID_THIRD, CANDIDATE_ID_SECOND, CANDIDATE_ID_FIRST])
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn candidates_can_be_sorted_by_name_and_salary(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;
    let by_name = candidates.list_where(&[("sort", "name")]).await.unwrap();
    assert_eq!(
        by_name.ids(),
        ids(&[CANDIDATE_ID_FIRST, CANDIDATE_ID_SECOND, CANDIDATE_ID_THIRD])
    );
    let by_salary = candidates
        .list_where(&[("sort", "-salaryExpectation")])
        .await
        .unwrap();
    assert_eq!(
        by_salary.ids(),
        ids(&[CANDIDATE_ID_SECOND, CANDIDATE_ID_FIRST, CANDIDATE_ID_THIRD])
    );
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn the_pool_can_be_narrowed_by_status_skill_seniority_remote_and_text(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;
    let cases: [(Query, Vec<String>); 6] = [
        (
            &[("status", "active")],
            ids(&[CANDIDATE_ID_THIRD, CANDIDATE_ID_FIRST]),
        ),
        (&[("skill", "rust")], ids(&[CANDIDATE_ID_FIRST])),
        (&[("seniority", "lead")], ids(&[CANDIDATE_ID_SECOND])),
        (
            &[("remotePreference", "onsite")],
            ids(&[CANDIDATE_ID_THIRD]),
        ),
        (
            &[("q", "uk")],
            ids(&[CANDIDATE_ID_THIRD, CANDIDATE_ID_FIRST]),
        ),
        (
            &[("status", "active"), ("q", "lond")],
            ids(&[CANDIDATE_ID_FIRST]),
        ),
    ];
    for (query, expected) in cases {
        let page = candidates.list_where(query).await.unwrap();
        assert_eq!(page.ids(), expected, "{query:?}");
        assert_eq!(page.total, expected.len() as i64, "{query:?}");
    }
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn an_unknown_sort_key_or_status_is_malformed(pool: PgPool) {
    let candidates = Candidates::seeded(pool).await;
    assert_eq!(
        candidates.list_where(&[("sort", "colour")]).await.err(),
        Some(Refusal::Malformed)
    );
    assert_eq!(
        candidates.list_where(&[("status", "asleep")]).await.err(),
        Some(Refusal::Malformed)
    );
}

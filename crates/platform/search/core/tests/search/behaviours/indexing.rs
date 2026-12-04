use crate::driver::Search;
use sqlx::PgPool;
use std::time::{Duration, Instant};

const NOTES: (&str, &str) = ("note", "view");
const USERS: (&str, &str) = ("user", "view");

/// 100k entries: three words from a small vocabulary each, as titles are.
async fn fill(pool: &PgPool, n: i64) {
    sqlx::query(
        r#"
        INSERT INTO search.entry (id, concept, title, keywords, related, scope_resource,
            scope_action, scope_attrs, app, route, updated_at)
        SELECT 'bulk-' || i, 'Notes',
            (ARRAY['alpha','budget','garden','review','plan','team','offsite','minutes','bike','lock'])[1 + i % 10]
              || ' ' || md5(i::text) || ' ' ||
            (ARRAY['north','south','east','west','spring','autumn','draft','final'])[1 + i % 8],
            '', '{}', 'note', 'view', '{"authorId": "x", "archived": "false"}', 'notes',
            '/notes', now() - i * interval '1 second'
        FROM generate_series(1, $1) AS i
        "#,
    )
    .bind(n)
    .execute(pool)
    .await
    .unwrap();
    sqlx::query("ANALYZE search.entry")
        .execute(pool)
        .await
        .unwrap();
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_search_uses_the_trigram_index(pool: PgPool) {
    let search = Search::with_embedder(pool, None).await;
    fill(&search.pool(), 100_000).await;

    let plan = search::testing::explain(&search.pool(), "budgte", &[NOTES, USERS])
        .await
        .unwrap();

    assert!(plan.contains("entry_document_trgm_idx"), "{plan}");
}

/// Not a benchmark: a guard against a plan that scans every entry, with room for a slow CI
/// machine. On a dev machine it answers well within 50 ms.
#[app_test_db::test(crate::driver::TEMPLATE)]
async fn a_search_over_a_hundred_thousand_entries_answers_quickly(pool: PgPool) {
    let search = Search::with_embedder(pool, None).await;
    fill(&search.pool(), 100_000).await;
    search.sign_in_as(users_api::seed::USER_ID_ALICE, &["admin"]);

    let mut timings = Vec::new();
    for q in [
        "budget",
        "gard",
        "offsite north",
        "reviw",
        "minutes final",
        "bike",
    ] {
        let started = Instant::now();
        assert!(!search.titles(q).await.is_empty(), "{q}");
        timings.push(started.elapsed());
    }
    timings.sort();
    let median = timings[timings.len() / 2];
    eprintln!("search over 100k entries: median {median:?}, all {timings:?}");
    assert!(median < Duration::from_millis(250), "{timings:?}");
}

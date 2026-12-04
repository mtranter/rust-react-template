//! ADR 0058: typeahead within 50 ms at 100k entries, using the trigram index.

use crate::driver::{ALICE, Model, Search};
use sqlx::PgPool;
use std::time::{Duration, Instant};

const WORDS: &[&str] = &[
    "alpha", "budget", "contract", "delivery", "estimate", "forecast", "garden", "harbour",
    "invoice", "journey", "kitchen", "ledger", "meeting", "network", "orchard", "pipeline",
    "quarter", "review", "schedule", "travel", "update", "vendor", "warehouse", "yearly",
];

/// 100k of Alice's notes, embedded, written straight into the table: the
/// worker would take minutes to make them.
async fn fill(search: &Search) {
    sqlx::query(
        r#"
        INSERT INTO search.entry (topic, id, concept, title, keywords, related, scope_resource,
            scope_action, scope_attrs, app, route, updated_at, text_hash, embedding, model)
        SELECT 'notes.note.v1', gen_random_uuid(), 'Notes',
               initcap(w[1 + (i % 24)]) || ' ' || w[1 + ((i / 24) % 24)] || ' ' || i,
               '', '{}', 'note', 'view',
               jsonb_build_object('authorId', $1::text, 'archived', 'false'),
               'notes', '/notes', now() - make_interval(secs => i), 'x',
               (SELECT array_agg(sin(i * 7 + d))::real[]::public.vector
                FROM generate_series(1, 384) d), 'fake'
        FROM generate_series(1, 100000) i, (SELECT $2::text[] AS w) words
        "#,
    )
    .bind(ALICE.to_string())
    .bind(WORDS)
    .execute(&search.pool())
    .await
    .expect("fill");
    sqlx::query("ANALYZE search.entry")
        .execute(&search.pool())
        .await
        .expect("analyze");
}

#[app_test_db::test(crate::driver::TEMPLATE)]
async fn the_query_uses_the_trigram_index_and_answers_quickly_at_100k_entries(pool: PgPool) {
    let search = Search::with_model(pool, Model::Fake).await;
    fill(&search).await;

    let plan = search.explain(ALICE, "pipeline revi").await;
    assert!(plan.contains("entry_search_text_trgm_idx"), "{plan}");

    // 50 ms is the target on a release build; a debug build, as tests run, is slower.
    let bound = Duration::from_millis(if cfg!(debug_assertions) { 250 } else { 50 });
    for q in ["pip", "pipeline revi", "garden 123", "kitchn"] {
        search.find(q).await;
        let mut best = Duration::MAX;
        for _ in 0..5 {
            let started = Instant::now();
            search.find(q).await;
            best = best.min(started.elapsed());
        }
        assert!(best < bound, "{q:?} took {best:?}");
    }
}

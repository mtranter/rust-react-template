---
id: 0086
name: Global typeahead search in the shell's action bar, served by a search Module
status: needs-triage
priority: P2
size: L
blocked_by: []
blocks: [0083, 0085]
source: Conversation 2026-12-04, ADR 0058 (proposed)
---

# Global typeahead search in the shell's action bar, served by a search Module

## Description

ADR 0058: `⌘K` lets a user jump to any record they may see, across apps. One operation, no pagination or filters.

## Proposed approach

- `crates/platform/search` with `search.entry`, a `pg_trgm` GIN index and a `tsvector`.
- A `SearchMapper` trait in `common` (pure; the first per-Module mapper, which 0084's `GraphMapper` will sit beside); mappers in `notes-api` and `users-api`.
- Subscriptions per Topic, version-guarded, backfilled; purge removes entries.
- Embeddings, always on: an `embedder` crate in `common` wrapping `fastembed` with quantized `bge-small-en-v1.5` (384 dims), loaded once per process from a pinned local cache baked into the image; `pgvector` in compose, the image and the test template DB; `embedding vector(384)`, `model`, `text_hash` on `search.entry` with an HNSW index.
- The worker embeds in batches, skipping unchanged text hashes; the server embeds the query.
- Ranking, in one query: exact then prefix matches on the title first, then reciprocal rank fusion (k = 60) of three rankings (trigram similarity, `ts_rank_cd` over the `tsvector`, and vector distance), then recency. Queries under 4 characters skip the vector ranking. No BM25: entries are a few words, so its term weighting adds little over `ts_rank_cd`, and Postgres needs an extension for it.
- `search_everything(q)`: 2 characters minimum, 5 per concept, 20 in all, scope and app visibility in SQL.
- Frontend: action bar in the shell, debounced, stale responses cancelled, keyboard navigable, grouped, Enter navigates.
- Record what the mappers, the Projection and the scope rule taught, for 0083 and 0084 to build on (in the ticket's notes or ADR 0058).
- `make generate`; docs in `crates/AGENTS.md`, `frontend/AGENTS.md`, the `events-and-projections` skill and the glossary.

## Acceptance criteria

- [ ] Typing part of a note title or an author's name finds the note; a typo still finds it.
- [ ] A user never sees an entry they can't see on its owning screen (endpoint test, ADR 0004).
- [ ] The query uses the trigram index (asserted) and returns within 50 ms for 100k entries on a dev machine.
- [ ] An exact or prefix match on a title always ranks above fused matches ("ali" puts "Alice" first).
- [ ] A fixed set of example queries checks the fused ranking in a test.
- [ ] A query by meaning ("meeting notes" finds a note titled "standup minutes") ranks it in the top 5.
- [ ] No network access is needed at runtime for the model (test with it disabled).
- [ ] Query embedding takes under 20 ms on CPU (benchmarked, not asserted in CI).
- [ ] e2e: `⌘K`, type, Enter lands on the record.
- [ ] `make check` passes.

## Notes for 0083 and 0084

- **Mappers live beside the topic, not in events.** `SearchMapper` is in its own pure crate, `app-search`, and a Module opts in by mapping a Topic it already publishes. Nothing is published for search. So a root with no Topic (today the `access` subject) can't be found yet; it needs a Topic of its own first, for its own reasons. `GraphMapper` should follow the same rule.
- **Mappers are registered in the server** (`search_sources` in `crates/server/src/modules.rs`), each with its own queue, so the search Module depends on no `-api` crate.
- **Scope travels as the owning policy's resource, action and attributes**, copied onto the entry, so the search Module checks the caller's plan against them in SQL without knowing the owner's rules. Hidden apps come from the ui-settings Topic, copied the same way.
- **`related` ids** let one entry be found by another's title (a note by its author's name) and keep it current when that title changes.
- **pg_trgm's default `word_similarity_threshold` (0.6) misses typos** like "piplene" (0.375). The query sets it to about 0.35 for its transaction.
- **A GiST `gist_trgm_ops(siglen=256)` index with `ORDER BY q <<-> text LIMIT 50` measured under 10 ms at 100k entries**, against about 67 ms for GIN when scoring every match. Prefer it if the 100k check fails on a slower machine.

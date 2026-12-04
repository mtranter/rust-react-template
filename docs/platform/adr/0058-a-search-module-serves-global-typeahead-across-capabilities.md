# A search Module serves global typeahead across Capabilities

Status: proposed (ticket 0086 builds it). Its own feature, separate from the Instance Graph ([ADR 0057](0057-a-knowledge-module-keeps-an-instance-graph-fed-by-events.md)), but it uses the same per-Module mappers and scope rule. Lives in the shell's global action bar ([ADR 0046](0046-the-spa-is-a-suite-of-apps-in-one-shell-each-with-a-few-areas.md)).

A user typing into the action bar wants to jump to a record, in any app they can use, in a few keystrokes. That is typeahead: a handful of best matches per keystroke, in tens of milliseconds. It is not a search screen. There is no pagination, filtering or sorting; a Module's own list screen does that.

**A platform Module, `crates/platform/search`, keeps one table:** `search.entry(id, concept, title, subtitle, keywords, scope, app, route, updated_at)`, with a `pg_trgm` GIN index on `title || keywords` and a `tsvector` for whole words. One row per record worth jumping to, never long text.

**Fed by events, through mappers in each Module's `-api` crate**, like the Instance Graph (ADR 0057): a pure function from the Published Record to an entry, choosing its title, subtitle, keywords, route and scope. A Module opts in by writing one. Version guards and the earliest backfill apply (ADR 0013, 0035); purges remove the entry.

**One operation, `search_everything(q)`**, returns at most 5 entries per concept and 20 in all, ranked by prefix match, then trigram similarity, then recency. There are no other parameters. Queries shorter than 2 characters return nothing. It is an MCP tool like every operation (ADR 0034), useful to an agent for resolving a name to an id.

**Scope is pushed in SQL before ranking** (ADR 0040), and entries are limited to apps the user may use (ADR 0047). A hidden record never appears and never affects the result.

**Hybrid ranking with local embeddings.** Entries carry a `pgvector` embedding (384 dimensions, HNSW index) from `bge-small-en-v1.5`, quantized, run in-process by `fastembed` (ONNX Runtime) on CPU. No outside provider, no Connection, no feature flag: it is always on. The worker embeds entries, skipping those whose text hash is unchanged. The server embeds the query (a few ms on one core) and fuses trigram and vector rankings with reciprocal rank fusion in one SQL query. Model files are baked into the image with the version pinned (ADR 0026) and loaded from a local cache, never downloaded at runtime. Each row records the model, so changing it means re-indexing, not a migration.

**Frontend:** a `⌘K` action bar in the shell, debounced (~150 ms), with stale responses cancelled, results grouped by concept, keyboard navigation, and Enter going to the entry's `route`. Static actions (navigate to an app, sign out) are mixed in on the client.

## Considered options

- **Rows in the Instance Graph.** Reuses its tables, but typeahead needs its own narrow, heavily indexed shape and must not wait on graph backfills. Kept separate; they share mappers and patterns, not tables.
- **Fan out to each Module's list operation.** No new store, but N calls per keystroke, ranking that can't be compared across Modules, and latency set by the slowest one.
- **A search engine (Meilisearch, OpenSearch).** Better relevance tuning, but another service to run and keep in sync, against ADR 0005. Postgres trigrams are enough at template scale.
- **Embedding-only search.** Good recall for vague queries, poor for "type the first letters of a name". Fused with trigrams instead.
- **A hosted embeddings API.** Better models, but a network call per keystroke, cost, and data leaving the deployment. A small local model is fast enough on CPU.

## Consequences

- Each Module that wants to appear in the bar writes one mapper and a test; `notes` and `users` show how.
- Search lags writes the way any Projection does. That's acceptable for jumping to a record, and the owning screen is always current.
- `note-search` stays as the example of a Module searching its own data in depth.
- Every process loading the model costs ~100 to 300 MB of memory, and the image and build carry ONNX Runtime.
- The glossary gains Search Entry and Action Bar.

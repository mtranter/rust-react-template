# A knowledge Module keeps an Instance Graph fed by events

Status: proposed (ticket 0084 builds it, 0085 is optional). Builds on [ADR 0056](0056-each-capability-declares-its-domain-graph-and-the-build-checks-it-in.md) (its types), [ADR 0012](0012-each-aggregate-root-has-a-topic-and-its-events-carry-its-state.md) and [ADR 0036](0036-modules-keep-event-fed-projections.md) (how it is fed), [ADR 0040](0040-code-declares-what-can-be-granted-admins-grant-it-at-runtime-and-lists-filter-in-sql.md) (who sees what) and [ADR 0045](0045-the-assistant-calls-the-apps-tools-as-its-user.md) (who calls it).

The Domain Graph says what a Note and a User are. An agent answering "what has this customer been involved in?" needs the instance: which nodes exist and how they connect, across Modules and Capabilities. Over MCP today it has to call one list operation per Module and join the results itself, which is slow, costly in tokens, and misses links it doesn't know to follow.

**A platform Module, `crates/platform/knowledge`, keeps the Instance Graph.** It is a Read Module: it owns two tables and never writes another Module's data.

- `knowledge.node(id, concept, label, props jsonb, owner_module, source_version)`: one row per instance of a declared Concept, keyed by the aggregate's id.
- `knowledge.edge(src, relation, dst, props jsonb, origin)`: `origin` is `declared` (from events) or `inferred` (ADR text below).

**It is fed by events, like any Projection.** It subscribes to the Topics of every Concept in the Domain Graph. Each owning Module supplies, in its `-api` crate, a pure mapper from its Published Record to nodes and edges, so the knowledge Module never depends on a core. Version guards (ADR 0013, 0016) keep it ordered, and the earliest backfill (ADR 0035) builds it from scratch. A Concept with no mapper is not in the graph, and `make check-graph` lists it.

**Postgres first, behind a `GraphStore` trait.** The operations call a `GraphStore` trait in the knowledge Module, and its only implementation is Postgres: recursive CTEs over composite indexes `edge(src, relation, dst)` and `edge(dst, relation, src)`, so each step is index-only. No graph database, keeping the one artifact (ADR 0005). Recursive CTEs will stop scaling at some size, worst for path finding and through hubs. When they do, an in-memory store (`petgraph`, rebuilt from the tables and fed by events) or a graph database fed as another Projection replaces the implementation, under its own ADR, without changing operations, tools or the scope rule.

**Bounds are part of the contract, from the first version.**
- Depth at most 3, and a fan-out cap per step.
- Hubs, nodes with more edges than a threshold, are returned but not expanded, and marked `hub: true`.
- `find_paths` searches from both ends and meets in the middle.
- Every graph query runs under a statement timeout. On timeout or a cap, the operation returns what it found with `truncated: true` rather than failing, so agents learn to narrow the question.

**Operations, so MCP tools for free:** `describe_domain` (ADR 0056), `find_entities` (by concept and label text), `get_entity`, `get_neighbours` (relation filter, depth up to 3) and `find_paths` (between two nodes, bounded). Summaries are written for agents.

**It never widens what anyone may see.** Each node carries the owning Module's row scope as a column, set by the mapper from the same facts the owner's `rows(..)` filter uses, and every query pushes the caller's scope in SQL. A node the caller can't see is neither returned nor traversed through. The assistant calls these as its user (ADR 0045). Retention flows through: a purge or anonymise event removes or redacts the node and its edges.

**Inferred edges are opt-in and kept apart (ticket 0085).** A Job (ADR 0043) may embed node labels with the same local model as search (ADR 0058: `fastembed`, quantized `bge-small-en-v1.5`, `pgvector`) for semantic `find_entities`, and may have an LLM extract relations from free text. Those edges have `origin = inferred`, a confidence and the source they came from. They are never used to decide, and tools return them only when asked.

## Considered options

- **Agents compose existing list operations.** No new code, but every question becomes many calls, and cross-Module links stay invisible.
- **A graph database (Neo4j, or Apache AGE in Postgres).** Cypher and fast deep traversal, but a second store or extension to run, back up and pin (ADR 0026) for queries that depth-bounded CTEs answer at template scale. It stays an option behind the same operations if one instance outgrows Postgres.
- **Each Module serves its own neighbours.** Keeps data at home, but a path across three Modules becomes a distributed query.
- **Joins on Published Views instead of events.** ADR 0055 allows views only within one Capability. The graph spans all of them, so it is a Projection.

## Consequences

- Agents get one entry point to the instance, scoped to their user.
- Each Module that wants to be in the graph writes one mapper and a test; the reference `notes` and `users` show the pattern.
- The knowledge Module has a queue per Topic and lags like any Projection, returning `503` until its backfill catches up.
- The glossary gains Instance Graph, Node, Edge and Inferred Edge.

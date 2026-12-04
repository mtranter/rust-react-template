---
id: 0084
name: A knowledge Module serves an event-fed Instance Graph, scoped to the caller
status: needs-triage
priority: P2
size: L
blocked_by: [0083]
blocks: [0085]
source: Conversation 2026-12-04, ADR 0057 (proposed)
---

# A knowledge Module serves an event-fed Instance Graph, scoped to the caller

## Description

ADR 0057: a platform Read Module projects every declared Concept's events into nodes and edges and serves graph queries as MCP tools.

## Proposed approach

- `make new-module` → `crates/platform/knowledge`; migrations for `knowledge.node` and `knowledge.edge` with scope column and indexes.
- A `GraphMapper` trait in `common` (pure), beside 0086's `SearchMapper` and reusing its patterns; mappers in `notes-api` and `users-api`.
- Subscriptions per Topic, version-guarded, backfilled (ADR 0035); purge events remove nodes.
- Operations `find_entities`, `get_entity`, `get_neighbours`, `find_paths`, scope pushed in SQL, all through a `GraphStore` trait with a Postgres implementation.
- Composite indexes `edge(src, relation, dst)` and `edge(dst, relation, src)`.
- Bounds: depth ≤ 3, per-step fan-out cap, hubs returned but not expanded (`hub: true`), bidirectional `find_paths`, a statement timeout; caps and timeouts return partial results with `truncated: true`.
- `make check-graph` reports Concepts with no mapper.
- `events-and-projections` skill: how to add a mapper.

## Acceptance criteria

- [ ] Creating a note shows a `Note -authored_by-> User` edge after one worker run.
- [ ] A user who can't see a note gets neither it nor paths through it (test through the endpoints, ADR 0004).
- [ ] `get_neighbours` and `find_paths` use indexes (asserted) and refuse depth > 3.
- [ ] A hub is returned with `hub: true` and not expanded; a capped or timed-out query returns `truncated: true` with partial results.
- [ ] The operations depend only on `GraphStore`, not on SQL directly.
- [ ] A journey covers note → graph → MCP tool.
- [ ] `make check` passes.

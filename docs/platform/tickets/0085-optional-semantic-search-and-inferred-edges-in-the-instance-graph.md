---
id: 0085
name: Optional semantic search and inferred edges in the Instance Graph
status: needs-triage
priority: P2
size: M
blocked_by: [0084]
blocks: []
source: Conversation 2026-12-04, ADR 0057 (proposed)
---

# Optional semantic search and inferred edges in the Instance Graph

## Description

ADR 0057's opt-in layer: `pgvector` embeddings for semantic `find_entities`, and LLM-extracted edges from free text, marked `inferred`.

## Proposed approach

- `pgvector` in compose and the pinned image (ADR 0026); off unless configured.
- An embeddings integration through a Connection (ADR 0050) with a fake for dev and e2e.
- A Job per node change embeds labels; a Job extracts relations, writing `origin = inferred` with confidence and source.
- `find_entities` gains `semantic: true`; graph tools take `include_inferred`.

## Acceptance criteria

- [ ] Without the Connection the graph works exactly as in 0084.
- [ ] Inferred edges never appear unless asked, and carry confidence and source.
- [ ] `make check` passes.

## Open questions

- Which embedding provider to scaffold first, and whether extraction belongs in the template or only in apps.

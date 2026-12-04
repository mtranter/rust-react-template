---
id: 0085
name: Optional semantic search and inferred edges in the Instance Graph
status: needs-triage
priority: P2
size: M
blocked_by: [0084, 0086]
blocks: []
source: Conversation 2026-12-04, ADR 0057 (proposed)
---

# Optional semantic search and inferred edges in the Instance Graph

## Description

ADR 0057's opt-in layer: `pgvector` embeddings for semantic `find_entities`, and LLM-extracted edges from free text, marked `inferred`.

## Proposed approach

- Reuse 0086's local embedder (`fastembed`, quantized `bge-small-en-v1.5`, `pgvector`); no Connection.
- Inferred-edge extraction still needs an LLM, so it alone is behind a Connection (ADR 0050) with a fake.
- A Job per node change embeds labels; a Job extracts relations, writing `origin = inferred` with confidence and source.
- `find_entities` gains `semantic: true`; graph tools take `include_inferred`.

## Acceptance criteria

- [ ] Semantic `find_entities` works with no outside service.
- [ ] Without the LLM Connection, everything but inferred edges works.
- [ ] Inferred edges never appear unless asked, and carry confidence and source.
- [ ] `make check` passes.

## Open questions

- Whether extraction belongs in the template or only in apps.

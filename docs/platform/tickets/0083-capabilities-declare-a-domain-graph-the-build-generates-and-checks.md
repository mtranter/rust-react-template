---
id: 0083
name: Capabilities declare a Domain Graph that the build generates, checks and serves
status: needs-triage
priority: P2
size: M
blocked_by: [0086]
blocks: [0084]
source: Conversation 2026-12-04, ADR 0056 (proposed)
---

# Capabilities declare a Domain Graph that the build generates, checks and serves

## Description

ADR 0056 gives agents a machine-readable map of the domain. Build the declaration, generator, check and `describe_domain` operation.

Comes after 0086, so the ontology is shaped by what the search Module's mappers and scope rule needed in practice; revisit ADR 0056 with those learnings before building.

## Proposed approach

- Schema for `concepts:` in `capability.yaml`; declare `Note`, `User` and the platform's Concepts (Connection, Role, ...).
- Relations are declared by the Module holding the id, with qualified `to:` (`<capability>/<Concept>`), `via:` (Published Record field), `cardinality` and `inverse`; `notes` declares `authored_by → platform.users/User` via `author_id`.
- `make graph` writes `docs/domain-graph.json` (+ JSON Schema) and `docs/domain-graph.md` (Mermaid), merging topics, event types, spec operations, glossary terms and citing ADRs.
- `make check-graph` in `make check`, CI and `scripts/check-changed.sh`.
- `describe_domain` operation (signed-in users) serving the embedded JSON; regenerate `openapi.json`.
- `make new-module` scaffolds `concepts: {}`; `scripts/init.sh` keeps the graph consistent (`make check-init`).
- Docs: root and `crates/AGENTS.md`, `new-module` skill, glossary.

## Acceptance criteria

- [ ] `make check-graph` fails on a stale file, an unknown relation target, a missing glossary term, or an undeclared Topic.
- [ ] It fails on a `via` field missing from the Published Record or not a `Uuid`/`Option<Uuid>`, and on a relation to a Capability whose `-api` the Module doesn't depend on.
- [ ] The generated graph shows each relation's `inverse` on the target Concept.
- [ ] `describe_domain` is listed by `/mcp` and returns the graph.
- [ ] `make check` passes.

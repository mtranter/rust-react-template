---
id: 0083
name: Capabilities declare a Domain Graph that the build generates, checks and serves
status: needs-triage
priority: P2
size: M
blocked_by: []
blocks: [0084]
source: Conversation 2026-12-04, ADR 0056 (proposed)
---

# Capabilities declare a Domain Graph that the build generates, checks and serves

## Description

ADR 0056 gives agents a machine-readable map of the domain. Build the declaration, generator, check and `describe_domain` operation.

## Proposed approach

- Schema for `concepts:` in `capability.yaml`; declare `Note`, `User` and the platform's Concepts (Connection, Role, ...).
- `make graph` writes `docs/domain-graph.json` (+ JSON Schema) and `docs/domain-graph.md` (Mermaid), merging topics, event types, spec operations, glossary terms and citing ADRs.
- `make check-graph` in `make check`, CI and `scripts/check-changed.sh`.
- `describe_domain` operation (signed-in users) serving the embedded JSON; regenerate `openapi.json`.
- `make new-module` scaffolds `concepts: {}`; `scripts/init.sh` keeps the graph consistent (`make check-init`).
- Docs: root and `crates/AGENTS.md`, `new-module` skill, glossary.

## Acceptance criteria

- [ ] `make check-graph` fails on a stale file, an unknown relation target, a missing glossary term, or an undeclared Topic.
- [ ] `describe_domain` is listed by `/mcp` and returns the graph.
- [ ] `make check` passes.

---
id: 0082
name: Modules within a Capability join each other's Published Views, enforced by the build
status: needs-triage
priority: P2
size: M
blocked_by: []
blocks: []
source: Conversation 2026-11-30, ADR 0055 (accepted), recruitment branch learnings
---

# Modules within a Capability join each other's Published Views, enforced by the build

## Description

ADR 0055 (accepted) lets a Module list, filter, sort or page by a sibling's columns by joining the sibling's Published View, but only when the sibling is in the same Capability. A sibling's data is never read through a view to decide. Data from another Capability still comes through a Projection. Accepting the ADR needs the build checks and the guidance to say so.

## Proposed approach

- `scripts/check-module-deps.sh`: allow `reads` in a write Module. Refuse a declared view whose providing Module is in another Capability's folder. Allow a core-to-core dev-dependency only between siblings of one Capability.
- `scripts/check-sql-schemas.sh`: unchanged rule (undeclared `<schema>.<object>` fails). Add a test case for a sibling's view.
- Reference: `note-search` joins `notes_api.note_v1` instead of projecting notes, and keeps its Projection of `users` (another Capability).
- Docs: `crates/AGENTS.md` (mechanism list, isolation, and "optimise for one feature in one module" becomes: a write feature writes only its own Module; a read feature may join, and extend, a sibling's views in its Capability), the `events-and-projections` and `new-module` skills, and the glossary (Published View, Projection, Read Module).
- Optional: a materialized-view example refreshed by a Schedule, only if a reference needs one.

## Acceptance criteria

- [ ] `make check-deps` fails a Module declaring a view of a Module in another Capability, and passes one declaring a sibling's.
- [ ] `note-search` serves notes with their authors' names, and a renamed note shows at once with no worker run.
- [ ] A consumer test asserts that its join on the view uses an index.
- [ ] `make check` passes.

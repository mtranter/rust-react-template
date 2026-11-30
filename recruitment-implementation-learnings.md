# Learnings brought across from the `recruitment` branch

The `recruitment` branch (origin/recruitment, 49 commits past `main` at b5350df) built a seven-module recruitment app (clients, candidates, crm, jobs, pipeline, interviews, placements) on the template. Everything domain-specific stays on that branch. What follows is what was generic and is now on `main`.

## ADRs

- **ADR 0053, workers wake on outbox notifications and poll only as a fallback** (new, proposed design). `AFTER INSERT` on `messaging.outbox` and `AFTER INSERT OR UPDATE OF run_at` on `messaging.job` call `pg_notify`; workers `LISTEN` and keep a slow fallback poll (`APP_WORKER_FALLBACK_MS` replaces `APP_WORKER_POLL_MS`). Motivation: the 1 s idle poll is most of a quiet tenant's DB load. Not yet implemented on either branch.
- **ADR 0054, any server instance answers any MCP session** (new, proposed design). Stateless `Mcp-Session-Id` signed with HMAC over the subject (`APP_MCP_SESSION_KEY`), our own streamable-HTTP handler, no per-instance session map, so `/mcp` scales out behind an ALB without stickiness. Not yet implemented.
- **ADR 0034** gains an "Amended by ADR 0054" note.

## Skills

- **`design-review`** (new, `.claude/skills/design-review/`): domain-agnostic UX rules from the recruitment rework. Choose screen shapes by the app's kind (a "desk" only where data has owners, dates or states), record pages with an information and action hierarchy (summary strip, side panel, action tiers, timeline), names that link to their records, empty sections that keep their shape, and dialogs whose context fixes their fields. Root `AGENTS.md` and `frontend/AGENTS.md` now point to it.

## Backend (common and server)

- `app_db::Worker` split from one 1037-line file into `crates/common/db/src/worker/{mod,relay,backfill,schedule,compaction,jobs,inspect}.rs`. No API change.
- `crates/server/src/config.rs` split into `config/{mod,auth,database,assistant}.rs`, and `telemetry.rs` into `telemetry/{mod,logs,otlp}.rs`. No behaviour change.
- Architecture lessons (from `docs/refactor-plan-backend.md` on the branch, applied there):
  - Decide on another module's data through its `-api` port (ADR 0009 rule 1), not a projection: the branch first decided from copies, which let unknown ids through and made placements retry until a copy caught up. It now passes `candidates::directory`, `jobs::directory` etc. into consumers' `module(..)`.
  - Keep a copy only for what it is for: sorting and filtering lists. Single-row display uses enrichment through the port. Retire dropped queues with a `messaging.retire` migration.
  - One service per aggregate root, request parsing in `web/parse.rs`, so handlers only translate.
  - Rejected: a shared projection crate, a `Project` derive over copy tables, shared test drivers, a BFF for boards.

## Frontend (shared code)

- `errorsOf` exported once from `src/lib/api-errors.ts`; every form uses it instead of a private copy.
- `useVersionedEdit` (`src/lib/use-versioned-edit.ts`): the whole If-Match / 412 / reload / "changed meanwhile" flow in one hook. `notes/edit-note-dialog.tsx` (the reference) and the theme editor use it, and `frontend/AGENTS.md` documents it.
- `useDebouncedInput` / `useDebouncedValue` (`src/hooks/use-debounced-input.ts`) replace hand-rolled `setTimeout` syncing of filter text with the URL.
- Shared search-param parsers in `src/components/data-table/list-search.ts`, and every route's `validateSearch` now lives in its feature's `*-search.ts` (`validateNotesSearch`, `validateAuditSearch`, ...) instead of inline in `router.tsx`.
- New shared components: `kanban.tsx` (drag-and-drop columns, `onMove` does the versioned edit, each card keeps a non-drag way to move, with tests), `record-page.tsx` (`RecordQuery`: one loading / not-found / record scaffold), `record-section.tsx` (titled section with actions beside the title, empty state that keeps its shape), `fixed-field.tsx` (a form field the opening screen already decided).
- `screens/shoot.ts` takes name filters: `pnpm run screens -- notes-` shoots a subset.
- Not brought: `record-link.tsx`, which is hard-wired to recruitment routes. Copy its shape per app.

## Process lessons

- Repeated plumbing in the reference feature gets copied by every new module (17 copies of `errorsOf`, 8 of the 412 flow): fix it in the reference first.
- Don't generalise "create then navigate" dialogs, filter bars or per-feature `labels.ts`: they differ enough that a wrapper costs more than it saves.
- `shell/capabilities.ts` stays one file, because `make check-modules` reads it.
- **ADR 0055 (proposed), drafted after the port:** modules within one Capability join each other's Published Views instead of keeping Projections of each other; Projections stay for data from other Capabilities. Ticket 0082 covers the build checks, the reference and the docs.

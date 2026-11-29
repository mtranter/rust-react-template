# Backend refactor plan (branch `recruitment`)

A survey of `crates/` for refactors that improve modularity. It is a plan only: nothing here has been changed. It is read against `AGENTS.md`, `crates/AGENTS.md` and the ADRs they cite. Duplication between modules is often deliberate (ADR 0009, 0038: "duplicate copies rather than share one"), so several obvious "dedupe" candidates are listed at the end as **not** worth doing.

Ranked by value.

## 1. Recruitment `-api` crates publish only events, so cross-module decisions run on projections

- **Location:** `crates/capabilities/recruitment/*/api/src/` (only `events.rs` in each); consumers `pipeline/core/src/application/service.rs`, `interviews/core/src/application/service.rs`, `placements/core/src/application/service.rs` (`place`: `sources.job_terms(..)`, `AppError::unavailable(".. isn't known yet")`), `pipeline/core/src/domain/application.rs` (only nil-checks `candidate_id`, `job_id`).
- **Problem:** ADR 0009's first rule: to decide or validate on another module's data, call its `-api` trait. No recruitment module provides one. So `pipeline` accepts an application for a candidate or job that doesn't exist (only a nil check), and `placements` decides a fee from its own copy, failing with `unavailable` and retrying until the copy catches up. That is the mechanism chosen by size/convenience, which the rules forbid, and it makes correctness depend on projection lag.
- **Change:** add ports as `crates/reference/users` does (`users_api::UserDirectory`): `candidates_api::Candidates::exist(ids)`, `jobs_api::Jobs::{exist, terms(id)}` (job's client and fee), implemented in each provider's `application/`, constructed in its `di.rs`, passed through `server/src/modules.rs` (`pipeline::module(candidates::directory, jobs::directory)`), stubbed in consumer drivers. Keep the copies only for what they are for: names shown or sorted on the board (rules 2–3).
- **Why:** closes a real validation hole, removes a retry-until-consistent path in the placement reaction, and makes the recruitment modules the reference-faithful example an app is copied from.
- **Size/risk:** medium-large (4 providers, 3 consumers, drivers, `modules.rs`). Behaviour change: creating with an unknown id becomes a 422 `invalid_field`. Needs `make generate` only if error docs change.
- **Depends on:** nothing. Do first; items 2 and 4 then shrink.

## 2. Copies that are only read to decide should go; copies read to show/sort should be justified per screen

- **Location:** `placements/core/src/db/copies.rs` (candidate, job, client rows), `interviews/core/src/db/copies.rs`, `pipeline/core/src/db/copies.rs`, `jobs/core/src/db/clients.rs`, `crm/core/src/db/subjects.rs`, plus their migrations and `COPIES` queue lists.
- **Problem:** five modules each keep projections of `candidates`/`jobs`/`clients`. Some columns serve sorting (`ApplicationSortKey::CandidateName`, `JobTitle`: rule 3, legitimate). Others serve only a single-item display (`with_names`, `listing`) or a decision (`job_terms`): enrichment (rule 2) or a port call (rule 1) would do, with no lag.
- **Change:** after item 1, per module drop the columns/tables used only to decide, and switch single-row display (`get`) to batch enrichment through the new ports where the copy isn't needed for sort/filter. Retire dropped queues with a `messaging.retire` migration (never by deleting the handler).
- **Why:** fewer subscriptions and tables to migrate, fewer `unavailable` states, smaller per-module context.
- **Size/risk:** medium; each module independently. Risk is in retirement migrations (queue names are forever).
- **Depends on:** item 1.

## 3. Split `app_db::Worker` (`crates/common/db/src/worker.rs`, 1037 lines)

- **Problem:** one type owns relay/dispatch, earliest backfill (`copy_chunk`), schedules, compaction, job claiming/retry/dead-lettering, clock-skew checks, and test inspection helpers (`published`, `outbox_end`, `published_after`, `dead_letters`). Unrelated changes (ADR 0033 compaction vs ADR 0035 backfill vs ADR 0043 jobs) collide in one file.
- **Change:** keep `Worker` as the facade and its builder/`run` loop; move each loop into a sibling file by concern (`worker/relay.rs`, `backfill.rs`, `schedule.rs`, `compaction.rs`, `jobs.rs`, `inspect.rs`) as `impl Worker` blocks, mirroring the existing `tests/delivery/` split. Consider gating the inspection helpers behind a `test` feature as `app_web::testing` is.
- **Why:** the layer rule "grow by adding files by concern" applied to the platform's busiest file. No API change.
- **Size/risk:** medium, mechanical, low risk; covered by `crates/common/db/tests/delivery/`.
- **Depends on:** none.

## 4. `crm` web layer: shared request parsing and a too-wide service

- **Location:** `crm/core/src/web/handlers.rs` (503 lines: `uuid`, `not_found`, `subject`, `date` helpers inline), `crm/core/src/web/models.rs` (346), `crm/core/src/application/service.rs` (`CrmService` with nine `Arc`s, `#[allow(clippy::too_many_arguments)]`, three roots).
- **Problem:** handlers mix DTO→command parsing with routing; one service struct carries every root's repository so any use case can reach any root, against "a use case saves exactly one root".
- **Change:** move parsing into `web/models.rs` (`TryFrom<CrmTaskRequest> for TaskInput`, etc.) or a `web/parse.rs`, so `handlers.rs` is translation only. Split `CrmService` into `ActivityService`, `TaskService`, `LeadService` (one per root, already one file per root in `application/`), each with only its repository; `Subjects` shared by `Arc`. One `CrmEndpoints` can take all three as `Data`.
- **Why:** the largest app handler file; the split makes the one-root-per-use-case boundary structural rather than conventional.
- **Size/risk:** medium; contained in one crate; driver unchanged since it goes through endpoints (ADR 0004).
- **Depends on:** none (independent of 1).

## 5. `crates/server/src/config.rs` (625) and `telemetry.rs` (459)

- **Problem:** `config.rs` parses every concern (DB, auth/OIDC, MCP scope, assistant model, connections key provider, observability) and builds some of them (`config::agent` is a module factory passed to `assistant::module`). Platform modules' config knowledge leaks into one server file that every platform change edits.
- **Change:** split into `config/{auth,database,assistant,connections,telemetry}.rs` behind the existing `Config` struct; keep building in server (config stays in `crates/server` per ADR 0003). Telemetry: separate the OTLP exporter setup from the log-format setup.
- **Why:** fewer merge collisions on platform upgrades (`TEMPLATE_VERSION` pulls), clearer ownership.
- **Size/risk:** small-medium, mechanical, low risk (`composed_app.rs`, `worker_bin.rs`).
- **Depends on:** none.

## 6. `access` web models (`platform/access/core/src/web/models.rs`, 766) and its driver (923)

- **Problem:** one models file for roles, grants, assignments, invitations, audit and permissions.
- **Change:** split `web/models/` by concern, matching `application/{rules,roles,assignments}.rs`; split `tests/access/driver.rs` into per-resource helper files. Note: access is pulled by apps via `TEMPLATE_VERSION`, so do this upstream in the template, not on this branch.
- **Size/risk:** small, mechanical.
- **Depends on:** none; coordinate with template upstream.

## 7. Interviews/placements id parsing helpers in `web/models.rs`

- **Location:** `interviews/core/src/web/models.rs` (`pub fn parse_uuid`, `parse_time`), `placements/core/src/web/handlers.rs`, `crm` (item 4).
- **Problem:** `parse_uuid` is `pub` in a models file; each module re-invents "bad path id → 404, bad body id → invalid_field".
- **Change:** if (and only if) a third copy keeps appearing, add two small helpers to `app_web` (`path_id::<T>(raw, what)` → 404, `field_id(raw, path)` → `invalid_field`) and use them in reference `notes` first so it is the copied pattern. Otherwise just make the interview ones private.
- **Size/risk:** small. Low value on its own; bundle with 4.

## Considered and rejected

- **A shared "recruitment copies" crate** for the candidate/job/client projections: explicitly rejected by `crates/AGENTS.md` (no projection crate other modules read); each module's copy carries only its columns.
- **A generic `Project` derive** for the near-identical `CandidateRows`/`JobRows`/`ClientRows`: each is ~25 lines of `query!` against its own schema; a macro would hide the SQL that `make check-sql` and `.sqlx` rely on.
- **Shared `driver.rs` scaffolding across module tests** (each 400–900 lines): drivers are per-module by design (they stub that module's ports); `app_web::testing` already holds the common part.
- **A backend-for-frontend over recruitment** for the board: rejected by ADR 0038.

## Suggested order

1 → 2 (sequenced), with 3, 4, 5 in parallel by different owners (disjoint files). 6 upstream. 7 folded into 4.

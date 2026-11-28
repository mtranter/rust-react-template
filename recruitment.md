# Tech Recruitment Capabilities (branch `recruitment`)

Coordinator log. Built by a swarm of workers, one module (backend crate + frontend feature) each.

## Capabilities chosen

| Phase | Module | What it does | Depends on (via events/projections) |
|---|---|---|---|
| 1 | `candidates` | Talent pool: candidate profiles, skills/tech stack, seniority, location, remote pref, salary expectation, status, notes | none |
| 1 | `clients` | Hiring companies and their contacts, fee agreement (% of first-year salary) | none |
| 1 | `jobs` | Job requisitions (role, required skills, salary band, location, status open/on-hold/filled/closed) for a client | `clients` projection (client name) |
| 2 | `crm` | Agency CRM: activity timeline (calls/emails/meetings) on candidates/clients/contacts, follow-up tasks with due dates, BD leads pipeline for prospect clients | `candidates`, `clients` |
| 3 | `pipeline` | Applications: candidate submitted to a job, stages sourced > screened > submitted > interviewing > offer > placed / rejected, kanban board | `candidates`, `jobs` projections |
| 3 | `interviews` | Schedule interviews for an application, outcome + feedback | `pipeline` projection |
| 3 | `placements` | Placement record on offer acceptance: salary, fee, start date, guarantee period; revenue report | `pipeline`, `jobs`, `clients` |

## Assumptions
- Single-tenant agency, users are recruiters; admins via existing access module.
- Cross-module references by id + local projections of the other module's events (per the events-and-projections skill), no direct crate calls.
- Workers verify with `make check-changed` / `cargo check` only (per user), no full `make check` or `check-init`.
- Reference modules (notes, etc.) left in place.
- No external integrations (job boards, LinkedIn) in this pass.

## Status (12:30): all 7 modules done
The final `CARGO_BUILD_JOBS=2 make check-changed` passes on the branch, e2e included (run by owl after the last commit).

App: one **Recruitment** app with areas for Candidates, Clients, Jobs, Pipeline (kanban), Interviews, Placements (with revenue) and the CRM (Activity, Tasks, Leads).

### UX rework: records and a desk, not nine tables
The app used to be one table per module. It's now built around how a recruiter works:
- **Today** (`/recruitment`, where the app opens): my follow-ups due, offers out (stage movable in place), interviews coming up, and past interviews still waiting for an outcome.
- **Record pages** (`/recruitment/candidates/$candidate`, `/jobs/$job`, `/clients/$client`, `src/pages/recruitment-records.tsx`). A candidate's page shows their applications with stage controls, interviews, history and follow-ups, and you can log, put forward or edit from there. A job's page shows its own pipeline board, interviews and brief. A client's page shows its jobs, contacts, history and follow-ups. Log activity and Add follow-up come preset to the record.
- Every candidate, job and client name links to its record: tables, board cards, interview rows, placements. Creating a candidate, job or client takes you to it.
- Board cards show time in stage, and the board scrolls instead of cramming 7 columns.
- Sidebar order follows the work: Today, Pipeline, Candidates, Jobs, Clients, Interviews, Tasks, Placements, Business development, Activity.

Known gaps and follow-ups:
- Next UX steps, which need backend support: matching candidates to a job by skills ("suggest candidates"), drag and drop on the board, a global search across people/jobs/clients in Go to, and "last contacted" on candidates.
- No deletes on most aggregates. The client owner is a free-text user id with no picker.
- The pipeline board loads at most 100 applications, and its pickers show the first 100 candidates and jobs.
- There's no cross-module existence check on write (ids are trusted, and names come from projections, showing "Unknown" until projected).
- Single currency.
- Full `make check` and `check-init` were not run, by request. Note that `make init` / check-init may need updating for the new modules.
- The 15 GB box OOMs on parallel test links, so use CARGO_BUILD_JOBS=2.

## Log
- 12:30 placements done (55dc2f5, 3242631, ef968a7, 28+4 tests). A placement is made on stage_changed→placed, with the fee taken from the client's feeBasisPoints at that moment, plus a revenue report by month and client. Topic placements.placement.v1.
- 12:09 pipeline done (lobster, fe80c3b, 22 backend + 3 frontend tests pass). Its shared lines are in the working tree for mosquito's registration commit: Cargo.toml/deny/server Cargo/modules.rs entries, composed_app TOOLS (create_application, get_application, move_application, list_applications), router.tsx /recruitment/pipeline route (search `jobId`), capabilities.ts Pipeline area (KanbanIcon, needs application/list), screens/scenarios.ts `pipelineScenarios`, openapi.json.

### pipeline (lobster)
- Module `pipeline` (crates/capabilities/recruitment/pipeline, seed MODULE=7). Aggregate Application {candidateId, jobId (plain uuids, no FK), stage sourced|screened|submitted|interviewing|offer|placed|rejected, salary? (yearly whole units), createdAt, stageChangedAt}. One application per (candidate, job): a second is 409 `conflict`.
- Rules: entering `offer` or `placed` needs a salary (given now or already set; a new one replaces it). `placed` is final. A move must change the stage. Any other move is allowed (back, forward, or rejected and reopened).
- Ops: create_application (POST /pipeline/applications), get_application, move_application (PUT /pipeline/applications/:id/stage, If-Match, {stage, salary?}), list_applications (filters jobId, candidateId, stage; sort candidateName|jobTitle|stage|stageChangedAt|createdAt; 503 until the copies catch up). Policy resource `application`, actions create/view/move/list, attrs id, candidateId, jobId, stage.
- Projections from earliest: `pipeline.candidate` (id, name) from candidates.candidate.v1, queue `pipeline.copy_candidates`. `pipeline.job` (id, client_id, title, status) from jobs.job.v1, queue `pipeline.copy_jobs`. Both are served through one Generations.
- Topic `pipeline.application.v1` (pipeline_api::events::v1::ApplicationTopic), key = id, events ApplicationCreated (`pipeline.application_created`), StageChanged (`pipeline.stage_changed`). Entity {id, candidateId, jobId, stage, previousStage? (only on StageChanged), salary?}.
- Frontend: Recruitment › Pipeline (/recruitment/pipeline?jobId=). A kanban with one column per stage and a card per application. The stage select moves it with If-Match. Moving to offer (or to placed with no salary) opens a salary dialog. There's an Add candidate dialog (candidate and job pickers, first 100 of each) and a job filter in the URL.
- Assumptions: there's no candidate/job existence check on write (neither exposes an -api trait), so unknown names show as "Unknown". There's no delete. Seeds use candidates' and jobs' seeded ids (well_known_id(4,1,1|2), (5,1,1|2)). Single currency. The board loads up to 100 applications (no paging on the board).
- 12:13 pipeline done (fe80c3b, 22+3 tests). Shared commit fb049c1 by mosquito covers pipeline and interviews registration, the interviews UI and openapi.json. Verified in a clean worktree: cargo check --workspace --all-targets, check-modules, tsc, biome and vitest (203 pass). Only placements remains.
- 12:05 interviews backend committed (7250ccd, 26 tests pass). Topic interviews.interview.v1 with events InterviewScheduled, Rescheduled, Cancelled and OutcomeRecorded. Feedback is never published. mosquito now owns the phase 3/4 shared registration files and openapi.json. crm done (7d24922, 4cae040, 3bdab4d). pipeline-api committed (2b08374).
- 11:57 Final pipeline schema: Application {id, candidateId, jobId, stage, previousStage?, salary?}. There is no candidateName/jobTitle, so consumers project candidates/jobs themselves. placed is final.
- 11:54 Pipeline schema (planned): topic pipeline.application.v1, keyed by application id. Events pipeline.application_created and pipeline.stage_changed carry Application {id, candidateId, jobId, stage sourced..placed|rejected, previousStage?, salary? (set on offer/placed), candidateName, jobTitle}. Phase 4 (interviews and placements) starts now against this schema.
- 11:54 jobs done (8090ed6): module, frontend, shared registration for crm and jobs, and openapi.json. 25 tests pass, as do composed_app, check-sql and deny. Pipeline worker lobster has started (MODULE=7). Reserved: interviews=8, placements=9.
- 11:45 crm compiles. Topics: crm.activity.v1 (ActivityLogged/Edited/Deleted), crm.task.v1 (TaskCreated/Edited/Completed/Reopened/TaskDue) and crm.lead.v1 (LeadOpened/Edited/StageChanged/Won/Lost/Converted).
- 11:39 candidates done (a3d87f1 frontend). The jobs topic is `jobs.job.v1`: events jobs.job_opened and jobs.job_updated carry Job {id, clientId, title, requiredSkills, salaryMin?, salaryMax?, location, workplace, status open|on_hold|filled|closed}. A failed `make spec` truncates openapi.json, so restore it from git.
- 11:38 giraffe done (c35d8d5): registered clients and candidates, added the Recruitment app with both Areas and the clients UI (4 tests pass). openapi.json is not regenerated yet (crm didn't compile at the time). Test linking OOM-killed under concurrent builds, so workers now use CARGO_BUILD_JOBS=2.
- 11:29 candidates backend committed (6e979aa, 23 tests pass). Topic `candidates.candidate.v1`, keyed by candidate id, retention 7d. Events `candidates.candidate_registered` and `candidates.candidate_updated` carry Candidate {id, name, email?, skills[], seniority junior..principal, location, remotePreference onsite|hybrid|remote, salaryExpectation?, status active|passive|placed|archived}. Private notes are not published. Final MODULE numbers: jobs=5, crm=6.
- 11:28 Phase 2 workers auto-spawned: ladybug (crm, MODULE=6) and hamster (jobs, MODULE=5). The next free MODULE is 7.
- 11:27 clients backend committed (fb56767, 30 tests pass). Topic `clients.client.v1`, keyed by client id. Events `clients.client_created` and `clients.client_updated` carry Client {id, name, industry?, feeBasisPoints, status prospect|active|dormant, owner?, contacts[{id,name,title?}]}. Frontend and shared registration still pending.
- 11:25 Seed MODULE numbers are final: clients=3, candidates=4. fox stopped and handed clients to giraffe. Both share a single 'Recruitment' App in the frontend shell.
- 11:23 Two duplicate workers (eagle and fox) were auto-spawned for candidates and clients. They kept writing after the stop, so I told them to quit. The owners are fish (candidates) and giraffe (clients). Parallel `make new-module` runs collide on the seed MODULE number and Cargo.toml, so later workers must re-check those.
- 11:21 User noted it's an agency recruiter, so added a `crm` module (phase 2, parallel with jobs). Asked the clients worker to add relationship status, multiple contacts and an owner recruiter.

### clients (giraffe)
- Module `clients` (crates/capabilities/recruitment/clients, seed MODULE=3): aggregate Client {name, industry, website, feeBasisPoints (0..=10000, bps of first-year salary), status prospect|active|dormant, owner (recruiter subject, text), notes} owning up to 50 Contacts {id, name, title/role, email, phone}.
- Ops: create_client (POST /clients), get_client, update_client (PUT /clients/:id, If-Match, whole replace; send a kept contact's id), list_clients (sort name|feeBasisPoints|createdAt), search_clients (by name prefix, projection). Policy resource `client`, attrs id, owner (for a future "own clients" scope).
- Topic `clients.client.v1` (clients_api::events::v1::ClientTopic), key = client id, events ClientCreated (`clients.client_created`), ClientUpdated (`clients.client_updated`). Entity v1::Client {id, name, industry?, feeBasisPoints, status, owner?, contacts: [{id, name, title?}]}. Contact changes are ClientUpdated (contacts are children, no own topic); contact emails/phones are deliberately not published.
- Frontend: Recruitment app (shell/capabilities.ts) hosting Candidates + Clients areas; /recruitment/clients page with table + create/edit dialog (fee entered as %).
- Assumptions: owner is a free-text subject (no user picker yet); no client delete; a placement's fee is copied from feeBasisPoints at placement time by placements.

### candidates (fish), 2026-11-28
- Module `crates/capabilities/recruitment/candidates` (seed MODULE=4). Aggregate Candidate: name, email?, skills[], seniority (junior|mid|senior|lead|principal), location, remotePreference (onsite|hybrid|remote), salaryExpectation? (yearly, whole units), status (active|passive|placed|archived), notes (private).
- Ops: `register_candidate`, `get_candidate`, `update_candidate` (PUT whole profile, If-Match), `list_candidates` (filters status, seniority, remotePreference, skill, q; sort name, createdAt, salaryExpectation).
- Topic `candidates.candidate.v1` (`candidates_api::events::v1::CandidateTopic`), keyed by id, 7d retention: `CandidateRegistered`, `CandidateUpdated`. Entity carries everything except notes; enums as lowercase strings.
- Assumptions: notes never published; skills normalised (trimmed, de-duped ignoring case); no delete, archive via status; scaffolded search projection dropped (list filters on own table do the job); single currency.
- Frontend: `/recruitment/candidates` with filters in the URL and add/edit dialogs (412 reload).

### jobs (hamster)
- Module `jobs` (crates/capabilities/recruitment/jobs, seed MODULE=5): aggregate Job {clientId (clients' id, plain uuid, no FK), title, description, requiredSkills (deduped ignoring case, ≤50), salaryMin/salaryMax (yearly whole units, min ≤ max, both optional), location, workplace onsite|hybrid|remote, status open|on_hold|filled|closed}.
- Ops: open_job (POST /jobs), get_job, update_job (PUT /jobs/:id, If-Match, whole replace incl. status), list_jobs (filters clientId, status, skill; sort title|clientName|status|createdAt; answers 503 until the copy of clients has caught up). Policy resource `job`, attrs id, clientId, status.
- Projection: `jobs.client` (id, name) from `clients.client.v1` from earliest, queue `jobs.copy_clients`. Jobs show and sort by client name from it; an unknown client shows as no name.
- Topic `jobs.job.v1` (jobs_api::events::v1::JobTopic), key = job id, events JobOpened (`jobs.job_opened`), JobUpdated (`jobs.job_updated`). Entity v1::Job {id, clientId, title, requiredSkills, salaryMin?, salaryMax?, location, workplace, status}. Description is deliberately not published. A status change is a JobUpdated (read `status`).
- Frontend: Recruitment › Jobs (/recruitment/jobs): a table with filters (client, status, skill) kept in the URL, open/edit dialogs with a client picker (first 100 clients by name).
- Assumptions: there's no client-existence check on write, because clients exposes no -api trait yet. A job may name a client the copy doesn't know yet. There's no job delete. Salary currency isn't modelled. Seeds point at clients' seeded ids (well_known_id(3,1,1|2)).

### crm (ladybug)
- Module `crm` (crates/capabilities/recruitment/crm, seed MODULE=6). Three roots: Activity {subject, kind call|email|meeting|note, summary, body, occurredAt, loggedBy}, Task {title, notes, dueOn (date), owner, subject?, done}, Lead {company, contactName/Email, estimatedValue, owner, notes, stage prospect|contacted|meeting|proposal|won|lost, clientId once converted}. Subject = {kind candidate|client|contact, id, clientId for a contact}.
- Ops: log/get/edit/delete/list_activities (filter by subject or clientId incl. its contacts), search_crm_subjects; create/get/edit_task, set_task_done, list_tasks (owner, done, due today|overdue|todayOrOverdue|upcoming), list_my_tasks; open/get/edit/move/convert_lead, list_leads. Resources activity, task, lead (attrs loggedBy / owner for later scopes), with every action granted to user and admin.
- Topics: `crm.activity.v1` (ActivityLogged/Edited/Deleted, no body), `crm.task.v1` (TaskCreated/Edited/Completed/Reopened/TaskDue), `crm.lead.v1` (LeadOpened/Edited/StageChanged/Won/Lost/Converted). TaskDue comes from a deferred job `crm.task_falls_due` at midnight UTC of dueOn, announced once while the task is open.
- Projections (from earliest): `crm.copy_candidates` (candidates.candidate.v1 to crm.candidate) and `crm.copy_clients` (clients.client.v1 to crm.client + crm.contact), used for subject names on activities and tasks and for the subject search.
- Frontend: Recruitment areas Activity (/recruitment/activity, timeline + log dialog with a subject picker), Tasks (/recruitment/tasks, my due today/overdue by default, ?show=), Business development (/recruitment/leads, a board by stage). Convert to client calls create_client and then convert_lead.
- Assumptions: owners are free-text token subjects (blank = the caller), with no user picker. Due dates are by UTC day. Subjects aren't validated against candidates/clients (records tolerate dangling ids). Any stage can follow any other until converted. Converting makes the client with a 20% default fee. Seeds reference candidates'/clients' well-known seed ids.
- 11:58 crm shared frontend wiring committed (router, capabilities, scenarios), and app-visibility.test.tsx updated for Recruitment as a second app. openapi.json left for lobster to regenerate.

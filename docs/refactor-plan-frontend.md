# Frontend refactor plan

Survey of `frontend/src` (excluding generated `src/api/`) on branch `recruitment`. Ranked by value. No code changed. Paths are from `frontend/`.

Overall the structure is healthy: features don't import each other, pages are thin, cross-module data goes through the generated client. The opportunities are mostly repeated plumbing that the reference code (`notes`) made every new feature copy, which is now copied 7 to 17 times.

## 1. Extract the versioned-edit flow into one hook

- **Location:** `features/{jobs/job-dialogs,candidates/candidate-dialogs,clients/client-dialogs,placements/update-placement-dialog,interviews/interview-dialogs,notes/edit-note-dialog,ui-settings/theme-editor}.tsx` (the `version` / `changedMeanwhile` state, `reload`, and the `try { mutateAsync(ifMatch(version)) } catch { if (isPreconditionFailed) reload() }` block). `interviews` already grew a local `useReload`.
- **Problem:** ~30 identical lines per edit, about 8 copies. The `412` rule in `frontend/AGENTS.md` (refetch, show alert, keep input, send reloaded version) is easy to get subtly wrong in a copy (for example forgetting to reset `changedMeanwhile`, or invalidating the wrong key).
- **Change:** `src/lib/use-versioned-edit.ts`: `useVersionedEdit({ initialVersion, fetchLatest, invalidate })` returning `{ version, changedMeanwhile, run(send: (headers) => Promise<T>) }`. `run` clears the flag, calls `send(ifMatch(version))`, on `412` reloads and rethrows. Mutation setup (`meta.reports`, `formFields`) stays at the call site. Update `notes/edit-note-dialog.tsx` first since it is the reference the AGENTS.md tells people to copy, then the AGENTS.md "Edits are versioned" bullet.
- **Why:** encodes a correctness rule once, and every future module's edit dialog gets shorter. The kanban `onMove` paths (`pipeline/board.tsx` `useStageMove`, `crm/leads.tsx`) can adopt it where they fit, not forced.
- **Size/risk:** medium, low risk: behaviour is covered by `note-editing.test.tsx`, `recruitment-records.test.tsx`, `placements.test.tsx`, `theming.test.tsx`, `interviews.test.tsx`.
- **Depends on:** nothing. Do before #4.

## 2. One `errorsOf` (field error renderer helper)

- **Location:** 17 private copies of `function errorsOf(errors: unknown[])` across every form (`grep -rn "function errorsOf" src/features`).
- **Problem:** pure duplication of the TanStack Form error → `FieldError` mapping. Trivial, but it is the most-copied function in the codebase.
- **Change:** export it once from `src/lib/api-errors.ts` (beside `submitErrors`, its counterpart) or `src/components/ui`-adjacent `src/components/form-errors.ts`; delete the copies.
- **Why:** cheap, zero design cost, and new forms stop copying it.
- **Size/risk:** small, very low risk. Typecheck plus existing form tests.
- **Depends on:** nothing. Good warm-up; can land with #1.

## 3. Shared search-param parsers and route-search placement

- **Location:** `features/{jobs/jobs-search,candidates/candidates-search,interviews/interviews-search,placements/placements-search}.ts` (each re-declares `text()` / `oneOf()`), and `src/router.tsx` (403 lines, with inline `validateSearch` bodies for access subjects/invitations/permissions/audit, clients, activity, tasks, pipeline, assistant).
- **Problem:** the coercion helpers are copied per feature, and half the validators live inline in the router while the other half live in features, so there's no one place to look. The router is growing linearly with every area.
- **Change:** add `searchText` and `searchOneOf` (and a `searchPage`) to `src/components/data-table/list-search.ts` next to `validateListSearch`. Move each inline validator out of `router.tsx` into its feature's `*-search.ts` (as jobs/candidates already do). Optionally split `router.tsx` into per-app route files (`src/routes/recruitment.tsx`, `src/routes/access.tsx`, `src/routes/platform.tsx`) assembled in `router.tsx`, keeping route ids unchanged.
- **Why:** one convention for URL state, smaller router, and `make init` / `make new-module` have a clearer seam per app. Only split the router if `scripts/init.sh` and `make new-module` can be updated in the same change (they edit `router.tsx`); otherwise do just the helper and validator moves.
- **Size/risk:** small for helpers, medium for the split. Risk is route-id typing and `init.sh`; covered by `router.test.tsx`, `shell.test.tsx`, `make check-init`.
- **Depends on:** nothing; the split must run `make check-init`.

## 4. Generic record-page scaffold (loading / missing / record)

- **Location:** `pages/recruitment-records.tsx` (231 lines, three record pages plus private `Missing` and `Loading`); `pages/role-page.tsx` and `integrations-page.tsx` handle the same states their own way.
- **Problem:** each record page repeats `isError → Missing`, `isPending → Loading`, and three record pages share one file. As records multiply this file becomes the app's dumping ground, and future modules will copy `Missing`.
- **Change:** move `Missing`/`Loading` into `src/components/record-page.tsx` (e.g. `<RecordQuery query what="candidate">{(c) => ...}</RecordQuery>`), and split `recruitment-records.tsx` into `candidate-page.tsx`, `job-page.tsx`, `client-page.tsx`. Keep the in-page `useState(1)` pagination as is unless a link should reproduce it.
- **Why:** consistent not-found/error states, and one page per file matches every other page.
- **Size/risk:** small to medium, low risk; `recruitment-records.test.tsx` covers it.
- **Depends on:** none strictly; easier after #1 since the edit dialogs these pages host shrink.

## 5. Debounced filter text as a hook

- **Location:** `features/jobs/job-filters.tsx`, `features/candidates/candidate-filters.tsx`, `features/crm/subject-picker.tsx` (and the note search) each hand-roll `useState` + two `useEffect`s + `setTimeout(300)` syncing a text input with a URL value.
- **Problem:** the sync logic (reset on external change, skip when equal, debounce) has subtle edge cases and is copied.
- **Change:** `src/hooks/use-debounced-value-sync.ts`: `const [text, setText] = useDebouncedInput(value, onCommit, 300)`.
- **Why:** removes a class of history/refetch bugs. Do not build a generic "filter bar" component: the filter bars differ in fields and are clearer as plain JSX.
- **Size/risk:** small, low risk.
- **Depends on:** nothing.

## 6. Split `pipeline/board.tsx` and `interviews/interview-dialogs.tsx` by responsibility

- **Location:** `features/pipeline/board.tsx` (385 lines: `JobPicker`, `PipelineBoard`, `CandidateApplications`, `ApplicationsAtStage`, `StageControl`, `SalaryDialog`, `useStageMove`), `features/interviews/interview-dialogs.tsx` (340 lines, four dialogs), `features/crm/tasks.tsx` and `leads.tsx` (list, row and create dialog in one file).
- **Problem:** several exported views with different consumers (pipeline page, candidate page, desk) in one file; `useStageMove` is shared by board and `CandidateApplications` and hides inside it.
- **Change:** `board.tsx` → `board.tsx` (board + card), `use-stage-move.ts`, `stage-control.tsx` (+ `SalaryDialog`), `candidate-applications.tsx`, `applications-at-stage.tsx`, `job-picker.tsx`. Interviews: one file per dialog. Public `index.ts` unchanged.
- **Why:** files map to what pages import; easier reviews. Purely mechanical.
- **Size/risk:** medium in lines, very low risk (no behaviour change, index exports fixed).
- **Depends on:** after #1 so the versioned code is moved once.

## 7. Shared "create in dialog, then go to it" pattern: leave as is

- **Location:** `NewJobDialog`, `NewCandidateDialog`, `NewClientDialog`, `NewApplicationDialog`.
- **Assessment:** similar shape (dialog, form, toast, navigate), but each differs in fixed fields, trigger and destination. A generic wrapper would need many props for ~15 saved lines each. **Not recommended**; noted so it isn't attempted. Same for the per-feature `labels.ts` files and the filter bars.

## Not recommended / checked

- Cross-feature imports: none (`lint:imports` holds). The shell's dependence on `features/access` and `features/ui-settings` is documented and intended.
- `shell/capabilities.ts` (274 lines) is data read by `make check-modules` with literal-on-one-line rules; splitting it would break that tooling.
- `src/components/ui/` is vendored shadcn: out of scope.

## Suggested order

1. #2 `errorsOf` (warm-up) and #1 versioned-edit hook, updating the notes reference and `frontend/AGENTS.md` together.
2. #3 search helpers and validator moves (router split optional, with `make check-init`).
3. #5 debounced input hook.
4. #4 record-page scaffold and split.
5. #6 file splits.

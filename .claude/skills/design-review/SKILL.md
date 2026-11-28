---
name: design-review
description: Review and fix the UX of an app built from this template, whatever its domain, when it feels like an "anemic CRUD app" (a table per module, dialogs that ask for everything, nothing connected). Use when asked to review, critique or improve an app's UX or workflow, before adding a module's screens, or when a screen is one table and a create dialog.
---

# Design review: from CRUD screens to the user's work

Extends `frontend/AGENTS.md`. If this file and the code disagree, the code wins: fix this file in the same change. Load `frontend-design` too for the visual side. This skill is about structure and flow.

`make new-module` generates screens per backend module: a list, a create dialog and an edit dialog. That is the right starting point and the wrong end point. Users don't think in modules. They think in **the things they deal with** (a person, a case, an order) and in **what needs doing now**. A review turns module screens into those.

## 1. See it as the user does

- Run `pnpm run screens` (from `frontend/`) and read every shot of the app, desktop and phone, before reading code. Note what a user can't do in one place.
- List the app's operations from `frontend/openapi.json`, with their query filters. The filters (`…Id`, `subjectId`, `stage`, `status`, `from`/`to`, `due`) are what make the screens below possible, usually without backend work.
- Write down the user's real day in a few sentences: what they check first, which records they move between, and what they create *from* what. Every finding should trace back to one of those sentences.

## 2. Symptoms of an anemic app

| Symptom | Fix |
|---|---|
| One area per module, all tables | Record pages plus a desk (below). Tables stay, as one way in. |
| Names in lists are plain text | Every entity name links to its record, everywhere: tables, cards, rows, timelines. |
| No page for one thing; edit is a pencil in a row | A record page per core entity, under its area (`/<app>/<area>/$id`). |
| App opens on an arbitrary list | It opens on a **desk**: what's due, what's waiting, what's coming up. |
| Related things live in other areas (a customer's history, a project's tasks) | Show them on the record, scoped by the filter the API already has. |
| Dialogs ask for context the screen already knows | Prefill it **and fix it** (section 4). |
| Creating something leaves you on the list | Go to the new record. |
| A board or list shows state but not urgency | Add age ("in stage 6 days"), overdue badges, counts, sorted by who's waited longest. |
| Too many sidebar areas, alphabetical or by module | Order by the work: desk first, then the main pipeline or queue, then core records, then logs and reports. |
| Columns that cram (7 kanban stages in a grid) | Fixed minimum column width with horizontal scroll, never truncated controls. |

## 3. The shapes to build

- **Desk** (the app's first area, at the app's root path). Two columns of short, actionable sections: my items due or overdue, things waiting on someone (approvals, quotes sent), what's coming up, what's past but unresolved (meetings with no outcome recorded). Each row is actionable in place and links to its record. Its `needs` is the action its main section uses.
- **Record page** (`Page` with the record's name as title, a one-line headline as `description` (status badge, the key facts, a link to its parent)). Primary actions sit on the right: log or note, then a labelled Edit. The body uses `RecordLayout`: **the work about it** in the main column (related items, each a `RecordSection` with its own create action, then history) and **facts about it** in the side column (details, contacts, follow-ups). A missing id renders "No such X", not an error toast.
- **Scoped building blocks.** Rather than new components per page, give existing feature components an optional scope prop and pass it through to the API's filters: `subject`, `customerId`, `projectId`, `upcoming`, `awaitingOutcome`. When scoped, a row hides the column the context already names (no "Customer: Acme" on Acme's page). Each gets a short `empty` message saying what absence means ("Nothing to follow up.").
- **Shared pieces** live in `src/components/`: `record-section.tsx` (`RecordSection`, `Facts`, `RecordLayout`), `record-link.tsx` (an entity name as a link, plain "Unknown" while a projection lacks it), `fixed-field.tsx`. Features never import each other: a record page in `src/pages/` composes several features.

## 4. Context fixes fields

A dialog opened from a screen inherits that screen's context, and **what the screen decided, the user can't change**. Booking a meeting for Jim from Joan's page makes no sense.

- Pass the context in: both the id and the display name (the page has it, so don't refetch or guess it from a list).
- Render it with `FixedField`: read-only, labelled, out of the tab order, visibly not an input. Never a select that is merely preselected, and never a picker with a clear button.
- **Narrow the remaining choices** to the context. From a customer, offer only their projects, and label the choice by what is left to pick ("Project", not "Engagement"). From a project, offer only its people. Pass the scope to the list query, and skip queries for fields that are fixed.
- The same dialog opened from a list page stays free. One component, an optional `scope` or `fixed` prop.
- Button labels follow the context: "Add follow-up" on a record rather than "New task", and a verb for what the record does ("Assign", "Put forward") rather than a generic "Create".

## 5. Smaller rules that keep coming up

- Prefer outline buttons for secondary record actions and one primary (filled) button per page.
- Show money, dates and durations as people read them. Show ages in days. Use the user's locale.
- Don't filter a picker's options more strictly than the record you came from allows. An "active only" picker breaks the dialog on an archived record's own page.
- An existing scenario whose `shows` finds a table `cell` by name breaks once names become links (the cell's accessible name grows). Find the `link` instead.
- A native `<option>` is never "visible" to Playwright. Wait for it with `{ state: "attached" }` and make `shows` the field.

## 6. Verify

- A test per new route in `src/test/<app>-records.test.tsx`, over MSW handlers that record each query. Assert that the page **sends the scope** (the `…Id` and `subjectId` filters), that names link to the right `href`, and that each fixed field is `readonly` with no clear button.
- A scenario per desk, per record page and per context-fixed dialog, over one consistent fixture world (the same few records across scenarios, with dates relative to now so "overdue" and "coming up" stay true). Run `pnpm run screens` and **look at** desktop and phone. A screen that passes but crams, truncates or puts focus on a fixed field is not done.
- `make check-changed` before calling it done. Record what changed, and what needs backend support next, in the app's notes.

A worked example is the recruitment app on the `recruitment` branch: `src/pages/recruitment-desk-page.tsx`, `src/pages/recruitment-records.tsx`, `src/test/recruitment-records.test.tsx` and `screens/recruitment-scenarios.ts`.

## 7. What usually needs the backend

Note these rather than faking them in the SPA: matching (suggest records that fit another), drag and drop moves that need a bulk or ordered endpoint, global search across entities in Go to, "last contacted" or other derived fields on a list, and lists over 100 items in pickers (they need search).

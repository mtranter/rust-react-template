---
name: design-review
description: Review and fix the UX of an app built from this template, whatever its domain, when it feels like an "anemic CRUD app" (a table per module, dialogs that ask for everything, nothing connected). Use when asked to review, critique or improve an app's UX or workflow, before adding a module's screens, or when a screen is one table and a create dialog.
---

# Design review: from CRUD screens to the user's work

Extends `frontend/AGENTS.md`. If this file and the code disagree, the code wins: fix this file in the same change. Load `frontend-design` too for the visual side. This skill is about structure and flow.

`make new-module` generates screens per backend module: a list, a create dialog and an edit dialog. That is the right starting point and the wrong end point. Users don't think in modules. They think in **the things they deal with** (whatever the app's core entities are) and in **the job they came to do**. A review turns module screens into those. What that job is differs per app, so every shape below is chosen by what the app's data and users actually have, not applied by default.

## 1. See it as the user does

- Run `pnpm run screens` (from `frontend/`) and read every shot of the app, desktop and phone, before reading code. Note what a user can't do in one place.
- List the app's operations from `frontend/openapi.json`, with their query filters. The filters (by a parent's `…Id`, by status, by date range, by owner) are what make the screens below possible, usually without backend work.
- Write down, in a few sentences, why a user opens the app and what they do there: what they look for first, which records they move between, and what they create *from* what. Every finding should trace back to one of those sentences. A finding that doesn't is decoration.
- Classify the app before choosing shapes. It may be **work-driven** (a queue of things to act on: tickets, approvals, deadlines), **record-driven** (look something up and act on it: a catalogue, a directory), **creation-driven** (make and refine one thing at a time: documents, designs, configurations), or **monitoring-driven** (watch numbers or states change). Most apps lean one way. The shapes below fit some kinds and not others.

## 2. Symptoms of an anemic app

| Symptom | Fix |
|---|---|
| One area per module, all tables | Record pages, and a starting screen fit to the app's kind (below). Tables stay, as one way in. |
| Names in lists are plain text | Every entity name links to its record, everywhere: tables, cards, rows, timelines. |
| No page for one thing; edit is a pencil in a row | A record page per core entity, under its area (`/<app>/<area>/$id`). |
| App opens on an arbitrary list | It opens where the user's job starts (see **Starting screen**). |
| Things that belong to a record live in other areas | Show them on the record, scoped by the filter the API already has. |
| Dialogs ask for context the screen already knows | Prefill it **and fix it** (section 5). |
| Creating something leaves you on the list | Go to the new record. |
| A list shows state but not what matters about it | Where the data has time or status, surface what the user would otherwise work out: age in a state, lateness, counts, sorted by what needs attention. Only where it means something to them. |
| Sidebar areas in module or alphabetical order | Order by use: the starting screen first, then what the user works in most, then reference data, then logs, reports and settings. |
| Columns that cram (many board columns in a grid) | Fixed minimum column width with horizontal scroll, never truncated controls. |

## 3. The shapes to build

- **Starting screen** (the app's first area, at its root path), chosen by the app's kind:
  - *Work-driven*: a **desk** of short sections, one per kind of attention the data can express. Examples are items assigned to the user, items late or near a deadline, items waiting on someone else, and items past an event but unresolved. Build only the sections the API's fields support. An app with no owners, dates or states has no desk.
  - *Record-driven*: search first, then recent or pinned records.
  - *Creation-driven*: the user's recent items and a clear "new" action.
  - *Monitoring-driven*: the summary figures, each linking to the records behind it.
  - If none fits, keep the main list as the start and improve it. Don't invent a dashboard.

  Each row on it is actionable in place or links to its record. Its `needs` is the action its main section uses.
- **Record page** (`Page` with the record's name as title and a one-line headline as `description`, laid out as in section 4). The body uses `RecordLayout`: **what belongs to it or happens to it** in the main column (its child or related records, each a `RecordSection` with its own create action, and any history the app keeps) and **facts about it** in the side column. Sections exist only for relationships the data has. A record with no children is a narrow `Page` of facts, and that is fine. A missing id renders "No such X", not an error toast.
- **Scoped building blocks.** Rather than new components per page, give existing feature components an optional scope prop and pass it through to the API's filters (a parent's id, a status, a time window). When scoped, a row hides the column the context already names (no "Parent: X" on X's page). Each gets a short `empty` message saying what absence means in that context.
- **Shared pieces** live in `src/components/`: `record-section.tsx` (`RecordSection`, `RecordSummary`, `RecordLayout`), `record-link.tsx` (an entity name as a link, plain "Unknown" while a projection lacks it), `fixed-field.tsx`. Features never import each other: a record page in `src/pages/` composes several features.

## 4. Hierarchy on a record page

A page where every section is a bordered box of the same weight reads as flat and disorganised. Give the page an order the eye follows, using only the theme's own tokens:

- **Three tiers of content.** First the *identity*: the title, plus a headline of status and one or two facts. Second a **summary strip** (`RecordSummary`): the handful of facts people open the record for, as small labels over values between two rules. Then the *body*. Facts that are only looked up occasionally go lower or into the edit form, not into the strip.
- **Two kinds of body, two surfaces.** The main column (what belongs to or happens to the record) sits on the page's own background, with lists in `bg-card` boxes. The side column (what supports it: notes, follow-ups) is a tinted panel (`bg-muted/60`, rounded). Tint, not another border, is what tells them apart.
- **An action sits next to what it acts on.** A section's action goes right beside its title, never pushed to the far edge: across a wide column the gap breaks the link, worst of all when the section is empty. Page-level actions are the only ones aligned right, beside the page title.
- **Empty keeps its shape.** An empty section shows a dashed box (`EmptySection`) where its list would be, so its title still has something under it and the page's rhythm holds. Where there's an obvious next step, its text names it. Review a record with nothing yet, not only a full one: add a scenario for it.
- **Three tiers of action.** One filled primary per page: the action that moves the record forward. Next, outline buttons for other page-level actions, with Edit labelled. Section actions are `ghost` and `size="sm"` beside the section title. Per-row actions are icon-only, and destructive ones show only on hover or focus. Feature dialog triggers take `variant` and `size` props so pages can set their tier.
- **Two tiers of text per row.** The title is `text-sm font-medium`, and everything about it (dates, owners, counts) is `text-xs text-muted-foreground`. Section titles are `text-base font-semibold`, quieter than the page title and louder than rows.
- **Shape follows content.** A time-ordered log is a timeline (a rail with an icon per kind), not a boxed table. Dated items lead with a date block (the month small, the day large). Progress through ordered states is a segmented bar, not only a select. Status words that matter go inline in colour ("Overdue since Nov 26") rather than as another badge.
- Done or past items are muted. What still needs action keeps full contrast.
- Don't repeat the context: a row on the record's own page omits the record's name.
- **On a phone** the side panel comes first (`order-*`). What is due must not sit below a long history.

## 5. Context fixes fields

A dialog opened from a screen inherits that screen's context, and **what the screen decided, the user can't change**. Creating something for record B from record A's page makes no sense.

- Pass the context in: both the id and the display name (the page has it, so don't refetch or guess it from a list).
- Render it with `FixedField`: read-only, labelled, out of the tab order, visibly not an input. Never a select that is merely preselected, and never a picker with a clear button.
- **Narrow the remaining choices** to the context. When the context fixes one side of a relationship, offer only the other side's records that relate to it, and label the choice by what is left to pick. Pass the scope to the list query, and skip queries for fields that are fixed.
- The same dialog opened from a list page stays free. One component, an optional `scope` or `fixed` prop.
- Button labels follow the context: the verb the user would say for that action on that record, rather than a generic "New" or "Create".

## 6. Smaller rules that keep coming up

- Show money, dates and durations as people read them. Use the user's locale.
- Don't filter a picker's options more strictly than the record you came from allows. An "active only" picker breaks the dialog on an archived record's own page.
- An existing scenario whose `shows` finds a table `cell` by name breaks once names become links (the cell's accessible name grows). Find the `link` instead.
- A native `<option>` is never "visible" to Playwright. Wait for it with `{ state: "attached" }` and make `shows` the field.

## 7. Verify

- A test per new route in `src/test/<app>-records.test.tsx`, over MSW handlers that record each query. Assert that the page **sends the scope** (the `…Id` and `subjectId` filters), that names link to the right `href`, and that each fixed field is `readonly` with no clear button.
- A scenario per starting screen, per record page and per context-fixed dialog, over one consistent fixture world (the same few records across scenarios, with any dates relative to now so time-based states stay true). Run `pnpm run screens` (`pnpm run screens -- <name part>` shoots only matching scenarios, for quick iteration) and **look at** desktop and phone. A screen that passes but crams, truncates or puts focus on a fixed field is not done.
- `make check-changed` before calling it done. Record what changed, and what needs backend support next, in the app's notes.

A worked example, of a work-driven app, is the recruitment app on the `recruitment` branch (its desk page, its record pages, their tests and screens scenarios). The shared pieces it grew are in `src/components/`: `record-page.tsx` (`RecordQuery`), `record-section.tsx`, `fixed-field.tsx` and `kanban.tsx`.

## 8. What usually needs the backend

Note these rather than faking them in the SPA: matching (suggesting records that fit another), drag and drop moves that need a bulk or ordered endpoint, global search across entities in Go to, derived fields on a list (a count, a latest date), and lists over 100 items in pickers (they need search).

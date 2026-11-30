# Modules within a Capability share data through Published Views, not Projections

Status: accepted (ticket 0082 builds it). Amends [ADR 0036](0036-modules-keep-event-fed-projections.md): a Module doesn't keep a Projection of a sibling in its own Capability. Amends [ADR 0047](0047-a-capability-owns-its-modules-and-each-app-shows-what-its-user-may-use.md): a Capability is the unit that shares a database, so its Modules may read each other's Published Views. Amends [ADR 0009](0009-the-cross-module-mechanism-follows-why-the-data-is-needed.md) and [ADR 0038](0038-the-module-owning-a-screen-serves-it-enriching-through-the-module-api-and-sorting-from-its-own-projection.md): listing by a sibling's columns joins its view. Brings back [ADR 0010](0010-cross-module-reads-join-published-views-in-a-read-module.md)'s join, but only inside one Capability and in any Module.

ADR 0036 replaced joins on Published Views with event-fed Projections, so that a provider could be lifted into its own service without breaking its readers. The first app built on the template, recruitment (branch `recruitment`), paid for that everywhere. Its seven Modules in one Capability kept eleven Projections, most of them of `candidates`, `jobs` and `clients`, almost all of them only to show a name or sort by it. Each one cost:
- a Subscription and a queue name that has to be kept for ever
- a backfill, and a `503` until its copy catches up
- lag that users can see ("I renamed the job, but the board still shows the old title")
- seeds that have to publish events
- a `messaging.retire` migration to remove it
- tests of its own

Some copies were also used to decide, which let unknown ids through and made `placements` retry until a copy caught up. A join on a view has none of these costs: one indexed query, always consistent, with nothing to rebuild.

The reason ADR 0036 gave for dropping views barely applies inside a Capability. A Capability is one product, maintained by one team (ADR 0047). Its Modules are lifted out together or not at all, so a provider never leaves its readers behind in another database.

**Within a Capability, a Module reads a sibling's data through the sibling's Published Views.** The provider publishes versioned views in its `<schema>_api` schema (`candidates_api.candidate_v1`), created by its own migrations. They expose only the columns it will support, never its tables. Each view has a Published Record in the provider's `-api` (`candidates_api::v1::Candidate`). A view only gains columns. A breaking change ships as `_v2` beside `_v1` until every reader has moved. Postgres refusing to drop or retype a column that a view uses is the tripwire. These rules are ADR 0010's, unchanged.

**The mechanism still follows why the data is needed (ADR 0009), with step 3 split by Capability:**
1. **To decide or validate**: the provider's `-api` trait, always, at any size. A view is never read to decide. That keeps every rule in the Module that owns it, and a write consistent with the provider's own checks.
2. **To show** a sibling's columns beside one row or a page: enrichment through the `-api` (ADR 0038), or a join on the view when the same query already reads one. Either is fine.
3. **To list, search, filter, sort or page by** another Module's columns:
   - in the same Capability: **join its Published View** in the consumer's own SQL.
   - in another Capability: **a Projection** (ADR 0036), as today.
4. **A read no one Module owns**: a Read Module. It may join views of Modules in its own Capability, and keeps Projections of other Capabilities' data.

**A write feature stays in one Module; a read feature may reach across its Capability.** This refines `crates/AGENTS.md`'s "optimise for one feature in one module". A feature that changes data writes only its own Module's tables, and never another's, through a view or otherwise. A feature that only reads may join a sibling's view, and may add a column to that view, or an index the join needs, in the sibling's migrations and Published Record. That puts two features' edits in one crate more often. It is cheap inside one Capability, whose Modules one team owns. Moving every such read into a Read Module would cost far more, since that takes a screen away from the Module that owns it (ADR 0038).

**Plain views by default, materialized only by choice.** A view is live. For a heavy aggregate, such as a revenue report over every placement, the provider may publish a materialized view instead. A Schedule refreshes it (`REFRESH MATERIALIZED VIEW CONCURRENTLY`, ADR 0043). It is named for what it is (`placements_api.revenue_by_month_v1`), and its readers accept the refresh interval as lag. It is never the first choice: if it were, this would just be a slower Projection.

**A view doesn't widen what anyone may see.** A view carries no row scope. So a consumer may only show a sibling's columns on its own rows, which the consumer has already scoped with `self.authorizer.rows(..)` and `push_scope`. A view never offers a way to list the provider's rows that the provider's own scope would hide. A provider whose rows are scoped per subject publishes only what it would show anyone allowed to see the consumer's rows. Retention also flows through a view on its own: when the provider purges or anonymises a row, the view stops showing it at once, which a Projection never did.

**The provider owns the indexes.** A consumer that sorts or filters by a view's column asks for an index on the provider's table in the provider's migrations. Inside one Capability that's the same team. The consumer's query plan is part of what the provider's tests protect: a test in the consumer asserts that the query uses an index, and a provider migration that drops it fails that test.

**Migrations run providers first, within a Capability.** A consumer's SQL refers to the view only at query time, not in its own migrations, so no migration depends across Modules. But a consumer's tests need the provider's real migrations and seeds in their template database. So a consumer core takes a dev-dependency on its sibling provider's core, test-only, as `note-search` did under ADR 0010. This is the one core-to-core edge, and it never crosses a Capability.

**Enforced by the build.**
- `[package.metadata.module] reads` lists every view a Module reads, write Modules included.
- `make check-deps` stops refusing `reads` in a write Module. Instead it refuses a declared view whose providing Module sits in another Capability's folder, and a core-to-core dev-dependency across Capabilities.
- `make check-sql` keeps refusing any undeclared `<schema>.<object>`.
- Platform Modules are each their own Capability, and the reference Modules are one Capability, `notes` (ADR 0047). So `note-search` may go back to joining `notes_api` views, but keeps its Projection of `users`.

## Considered options

- **Keep Projections everywhere** (ADR 0036, today). This is uniform and survives any Module being lifted out on its own. But it charges the full cost of a Projection for every name shown or sorted between sibling Modules, which split along team lines that don't exist inside one Capability. Recruitment showed that this cost dominates, and that people reach for the copies to decide as well.
- **Views everywhere** (ADR 0010 as first written). Simplest, but it couples every Capability's database to every other's and to the platform's. A Capability could no longer be lifted out, nor `access` or `users` be hosted apart. The boundary between Capabilities is where that matters.
- **Materialized views refreshed on a Schedule as the default.** This is closest to "batch data products", but it brings back the lag and a job to run, and a stale read looks like missing data, which is most of what this ADR removes. It stays an opt-in for aggregates that are too heavy to compute live.
- **Enrichment through the `-api` only** (ADR 0038 step 2). Consistent, and needs no views. But it can't sort, filter or page by the other Module's columns, which is exactly what a board or a "candidates by job" list needs.
- **A shared schema or crate per Capability.** Rejected by ADR 0047: it becomes the crate every feature edits, and two Modules writing one fact is the coupling that matters. Views keep one writer per fact.
- **Foreign keys between sibling Modules.** Still rejected (ADR 0002). A view reads, it doesn't constrain. Ids stay plain `uuid`s, validated through the `-api` trait.

## Consequences

- A Capability, not a Module, is the unit that can be lifted into its own service. Lifting one Module out of its Capability first means replacing its views with a Projection in each sibling that reads them.
- Lists that use a sibling's columns are consistent and immediate. No `unavailable` while a copy catches up, no queue to retire, and seeds no longer need to publish events for siblings' sake (they still publish for other Capabilities and reactions).
- Providers carry more responsibility: their `_api` views are a supported surface, their migrations must keep them compiling, and they own the indexes that siblings' queries rely on.
- A sibling's slow query can load the provider's tables. Shared tables in one database already allow that, and the index tests limit it.
- Recruitment drops the copies in `pipeline`, `interviews`, `placements`, `jobs` and `crm` that hold other recruitment Modules' data. Those Modules join `candidates_api`, `jobs_api`, `clients_api` and `pipeline_api` views, and their queues are retired with `messaging.retire`. A copy of a platform Module (`users`) stays a Projection.
- The template's guidance changes with it: `crates/AGENTS.md` (the mechanism list, isolation), the `events-and-projections` skill (when not to project), the `new-module` skill, the glossary (Published View, Projection), and `make check-deps` / `make check-sql` (ticket 0082).
- Not decided here: per-Module Postgres roles with `SELECT` only on the `_api` schemas a Module declares (`crates/AGENTS.md`, "not built"). That would make this boundary enforced by the database rather than by a grep.

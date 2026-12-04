# Rust + React template

A clone-and-go template: a Rust modular-monolith backend whose OpenAPI Spec drives a type-safe React frontend. Terms here have one meaning across the codebase; if code or conversation drifts from them, the drift is the bug. This file is a glossary only: decisions and their reasons live in `docs/platform/adr/`. The business domain's terms, once there is one, live in the root `GLOSSARY.md`.

## Architecture

**Modular Monolith**:
The overall architecture: many isolated Modules compiled and deployed as a single artifact. Isolation is real, enforced by the compiler and CI (ADR 0017), not merely conventional; the single artifact is a deployment choice, not an isolation compromise.

**Module**:
A self-contained unit of the business domain (e.g. `users`, `notes`). Each is its own crate and owns everything it needs: its HTTP surface, its business logic and its persistence, including its database schema and migrations. Designed to be **liftable**: extractable into a standalone service with little surgery, because it declares its own dependencies and never reaches into another Module's internals.

**Capability**:
One product of the suite (a CRM, timesheets, billing) and the code's name for it (ADR 0047): a folder of the Modules it owns, `crates/capabilities/<capability>/`, beside a `capability.yaml` holding its id and its label for admins. Every Module belongs to exactly one Capability, the one whose folder it sits in; the platform's Modules are each their own (`access`, `assistant`) and the reference Modules one, `notes`. A Capability *keeps* its Modules' data (it is where that data is written and answered for), has one App, and groups the Catalog admins grant from. It is not a crate and owns no code, tables or `-api`: its Modules meet only through their Module APIs, as any two Modules do.
_Avoid_: Product (in code), bounded context, App (for the backend's grouping)

**Layer**:
A horizontal concern within a Module. There are exactly four (a Read Module has no Domain Layer):
- **Web Layer**: the Module's HTTP surface, its operations and request/response shapes. The only Layer that knows the web framework. Translates requests into Commands and hands them to a Service.
- **Application Layer**: the Module's use cases, as Services. Defines the Repository interfaces. Knows nothing of HTTP or the database.
- **Domain Layer**: the business rules, as Aggregates and Value Objects. Knows nothing of HTTP, the database or Repositories. Depends only on pure crates.
- **DB Layer**: persistence. The only Layer that knows SQL and the database driver. Implements the Repository interfaces.
_Avoid_: Tier

**Common**:
Shared cross-cutting capability owned by no Module, split into focused crates. A **pure common** crate carries no web or database dependency and may be used by any Layer, the Domain included. A **framework-coupled common** crate carries one, and only the Layer sharing that concern may use it.
_Avoid_: Shared, utils

**Server**:
The single deployable unit. It assembles every Module's HTTP surface into one service, applies cross-cutting middleware, serves the Spec, and hosts the compiled frontend. It holds no business logic.

## The domain

**Aggregate**:
A domain object that owns its own consistency: its state changes only through its domain actions, each of which either succeeds or returns a domain error and leaves it unchanged. It is what a Repository loads and saves as a whole, never a row or data-transfer object.
_Avoid_: Entity (for the whole), model, record

**Aggregate Root**:
The entity at the top of an Aggregate, through which everything in it is loaded, changed, saved and announced. It draws the consistency boundary: what must change together, in one transaction, under one version. It has a Repository, a Topic and the Aggregate's only version. A Module may own several (ADR 0030).
_Avoid_: Parent (except relative to a Child Entity)

**Child Entity**:
An entity with an identity inside an Aggregate, owned by its Aggregate Root (e.g. an Item of a Note). It has no Repository, Service, Topic or version of its own, carries its root's ETag, and is announced by Events on its root's Topic.
_Avoid_: Sub-aggregate, nested resource

**Value Object**:
A domain type defined by its value rather than an identity, valid by construction (e.g. an email address). Holding one proves it passed validation.

**Command**:
A named intent to change the domain (e.g. register a user, edit a note). Built by the Web Layer from a request and passed through a Service to an Aggregate's domain action.

**Service**:
An Application-Layer type that carries out a Module's use cases. For each it asks a Repository for an Aggregate, invokes a domain action with a Command, and saves the result in a Unit of Work. It owns rules no single Aggregate can decide (e.g. uniqueness across all users), but not rules an Aggregate can enforce itself.

**Repository**:
The interface, defined by a Module's Application Layer, through which a Service loads and saves Aggregates. The DB Layer provides the real implementation. The seam that keeps the database out of the Application and Domain Layers.

**Unit of Work**:
One database transaction a Service opens for a use case: every Aggregate it saves, and every Event it publishes into it, commits together or not at all.

**Clock**:
Where the application reads the time. Injected, so a test can fix it and move it.

## Between Modules

**Module API**:
The small, pure surface a Module offers to other Modules in-process, in its own `<module>-api` crate: Module API traits, Published Records, Topics and a description of its Seed, with ids crossing as plain values. The only way one Module may depend on another. Distinct from the Web Layer, a Module's HTTP surface for clients.
_Avoid_: Interface crate, contracts

**Published View**:
A versioned, read-only view of a Module's data (e.g. `users_api.user_v1`) that other Modules' SQL may read, in a schema named for the Module API: a data product the Module publishes for querying. It is to SQL what the Module API is to Rust. It only gains columns; a breaking change is a new version beside the old. No Module reads them any more: a Module keeps a Projection instead.

**Published Record**:
The plain Rust row of a Published View (e.g. `users_api::v1::User` for `users_api.user_v1`), in the providing Module's API. It describes the Module's Seed data to other Modules and is what their tests assert against. It never stands in for the Aggregate, and a Module API trait never returns it.

**Read Module**:
A Module that owns no source data and enforces no business rules: it answers queries no one Module owns (notes with their authors' names) from its own Projections of other Modules' Aggregate Roots, returning Read Models. It has Web, Application and DB Layers but no Domain Layer.

**Projection**:
A Module's own copy of Aggregate Roots, kept in its own tables from their Topics by Subscriptions starting from `earliest`: usually another Module's roots, to list or search by their columns, or its own in a shape its Aggregate's tables can't serve. Any Module may keep one; a Read Module is one that keeps nothing else. Common code applies each Event only when it is newer than the copy and keeps a tombstone for a removed root; the Module writes only its rows. It **catches up** once every Event its Topics held when its Subscriptions were registered, relayed by then or not, is delivered and handled. A rebuilt copy is a new **Generation** (new tables, new queues), served once it catches up; until any has, a read served from it answers that it is unavailable.
_Avoid_: Cache, replica

**Concept**:
A kind of thing the domain is about, declared under `concepts:` in its Capability's `capability.yaml` (ADR 0056): an Aggregate Root with its Topic, or a record with no Topic, owned by a named Module. Its name is a term in a glossary, and `<capability>/<Concept>` names it across Capabilities (`notes/Note`).
_Avoid_: Entity (for the declaration), type, class

**Relation**:
A named edge from one Concept to another, declared by the Module holding the target's id (ADR 0056): its target (`to`), the field of the Published Record that holds the id (`via`, a `Uuid` or `Option<Uuid>`), its cardinality (`many-to-one`, `one-to-one`) and its `inverse`, the edge read from the target's side. Never a foreign key. Many-to-many is a Concept of its own.
_Avoid_: Association, foreign key, link

**Domain Graph**:
Every registered Capability's Concepts and Relations, merged with their Topics, event types, operations, glossary terms and the ADRs citing them: `docs/domain-graph.json` (with its JSON Schema) and `docs/domain-graph.md`, written by `make graph`, checked by `make check-graph`, and served to signed-in callers by `describe_domain` (ADR 0056).
_Avoid_: Ontology, schema, knowledge graph (ADR 0057's instances)

**Search Entry**:
One row in the `search` Module's projection for a record worth jumping to from the Action Bar: a title, keywords, a scope, an app and a route, mapped from a Topic's entity by the owning Module's `SearchMapper`. Never long text.

**Action Bar**:
The shell's Go to dialog (⌘K): the apps' areas, the shell's actions, and the Search Entries the caller may see.

**Read Model**:
A shape assembled for reading, such as a note with its author's name, rather than an Aggregate. It is never saved and protects no invariants.

**Enrichment**:
Adding another Module's columns to a page a Module has already read from its own tables, with one batch call to the provider's Module API for that page's ids. For showing only: sorting, filtering, searching or paging by those columns needs a Projection.

## Events

**Event**:
Something that happened to an Aggregate, announced for Modules to react to (e.g. a user registered). A fact, named in the past tense, never a request for something to be done. Its type is published in the Module API as one of its Topic's, and it carries an Event Payload. Every change to an Aggregate publishes one, recorded in the Outbox in the same Unit of Work as the change. The publisher doesn't know who listens.
_Avoid_: Message, command, notification

**Topic**:
Every Event that happens to one kind of Aggregate Root (e.g. `users.user.v1`), keyed by the root's id. Declared in the Module API with an exhaustive list of its Events and a **Retention**, how long the Outbox keeps its history, and versioned as a whole.

**Event Publisher**:
The interface, in common code, through which a Service publishes an Event into its Unit of Work, beside the Repository it saves through. The DB Layer's implementation writes it to the Outbox.

**Event Payload**:
What an Event carries: the **entity**, the Aggregate Root's whole state as it now is but its audit fields, so a Subscriber need not call back (event-carried state transfer); and a **context** saying what happened where the state can't (e.g. the id of the Child Entity removed).

**Event Envelope**:
The CloudEvents wrapper every Event is stored and delivered in: its id, source Module, Topic, type, key (the root's id), the root's version and time, around its Event Payload, and the Trace Context it was published in, when there is one.

**Subscriber**:
A Module's reaction to an Event, or to every Event of a Topic, another Module's or its own (e.g. archiving a deleted user's notes, welcoming a registered user). It changes only its own Module's data, and may run more than once. Each is a **Subscription**: its own queue, registered when migrating, which **starts** from `latest` (only Events relayed after it was registered) or `earliest` (also given every Event its Topic's Outbox held when it was registered, copied in by the Worker a chunk at a time).
_Avoid_: Listener, consumer, handler (for the concept)

**Outbox**:
Where a Unit of Work records its Events, so they are delivered if and only if it commits. Shared by every Module and owned by none. A **compacted** log: the Worker deletes a relayed Event once it is older than its Topic's Retention and a later one of its key exists, so every key's latest Event stays forever.

**Worker**:
The process that delivers Events to their Subscribers, runs Deferred Jobs once due and turns each Schedule's due slot into a run, each delivery in its own Unit of Work, in order per key, retrying a failure and setting it aside as a **Dead Letter** once its attempts run out.

**Deferred Job**:
A command a Module defers to its own handler, due at a time it chooses (e.g. archive a note at its `archiveAt`): written in the Unit of Work that causes it, named by a **key** within its type, so deferring again with the key reschedules it and cancelling removes it. The Worker runs it as `System` once it is due by the Clock, retrying it like any delivery. Not an Event: no other Module hears of it.
_Avoid_: Scheduled event, timer, task

**Schedule**:
A Module's recurring work, declared in code beside its Subscribers: a stable name, a five-field cron expression, always UTC (`0 3 * * *` is 03:00 every day), and a handler. `migrate` registers it, and the Worker's poll loop turns each **slot** (a time the expression names) that falls due into one run, as `System`, telling the handler the slot, retried like any delivery. After downtime it runs once, for the last slot missed; a slot due while the last run is still pending or running is skipped. Deleting its declaration **retires** it at the next `migrate`: no more runs, and its pending run removed; declaring its name again reactivates it.
_Avoid_: Cron job, timer, recurring job

**Bus**:
The broadcast between the app's instances (ADR 0039), so a stream held by one hears what happened on another. Best effort, unlike the Outbox: a message sent while an instance can't hear it is lost to it, and it is told only of a **Gap**, its cue to recheck the truth the database holds. Carries named **Channels**; a **Hub** fans one instance's subscription out to the streams it holds.
_Avoid_: Event bus, message queue (it delivers no Events and queues nothing)

## HTTP

**Spec**:
The OpenAPI description of the backend's HTTP surface, derived from the code (the code is the source of truth). The contract the frontend is generated against.
_Avoid_: Schema, swagger

**Generated Client**:
The TypeScript produced from the Spec: the types and data-access layer the frontend calls the backend through. A build output, never edited by hand.

**Idempotency Key**:
A client-chosen value sent as the `Idempotency-Key` header on an unsafe request (POST, PUT, PATCH, DELETE), so that a retry with the same key and the same request runs at most once and gets the first successful answer replayed. Scoped to its caller (ADR 0032).
_Avoid_: Request id (which only correlates logs and responses)

**Tool**:
An operation of the Spec as an AI agent calls it over MCP, at `/mcp`: named by the operation's id, described by its summary, and answered by sending the operation's own request in-process (ADR 0034). Every operation is one unless deliberately kept REST-only.
_Avoid_: Endpoint, command (for a tool)

## Telemetry

**Trace**:
The tree of spans one request, tool call or Deferred Job's run makes, through every SQL query and, across the Outbox, every Subscriber's reaction to the Events it published (ADR 0044). Named by its **trace id**, which an `ErrorBody` carries as `traceId` and a log line as `trace_id`.
_Avoid_: Request id (which names one request, not what followed from it)

**Trace Context**:
The W3C `traceparent` (and a vendor's `tracestate`) naming a Trace and the span to continue it from: read from a request's headers, and carried in an Event Envelope so the Worker continues the publisher's Trace.

**Metric**:
One of the fixed set of measurements the binaries export over OTLP (ADR 0044), named by OpenTelemetry's semantic conventions where one exists, with attributes from small closed sets only.

## Authorization

**Sign-in**:
How the embedded SPA gets a user's token: it sends them to the identity provider's hosted page (authorization code with PKCE, as a public client), and keeps the tokens it comes back with in the tab's `sessionStorage`, sending the access token on every request. The app has no sign-in screen or session of its own; with no `/auth/config`, as in dev, the SPA signs no one in (ADR 0042).
_Avoid_: Login, session (the server keeps none)

**Principal**:
Who is acting: a user, with an id (the token's `sub`), roles, `user` plus their Assignments, and the Actor, the agent acting for them if any, or `System`, the worker's and seeds' caller, acting on facts already decided, which policies don't apply to. Built on every guarded request from the token's subject and the rule set in force, never the token's own `roles` claim (ADR 0040, 0041).
_Avoid_: User (for the caller), identity, Subject (that is whom it acts for, as `access` records them)

**Actor**:
The agent acting for a Principal, if any: its id and, behind it, the chain of agents it in turn acts for, outermost first. Read from the token by the resolver: the outermost `sub` of an [RFC 8693](https://www.rfc-editor.org/rfc/rfc8693.html) `act` claim, with the nested `act`s as its chain; otherwise the token's client (`client_id`, else `azp`) when it isn't one of the app's own, listed in `APP_FIRST_PARTY_CLIENTS`. `None` when the user acts themselves. An agent acting for no one signs in with client credentials, so its token's subject and its Actor are both its own client: a Subject that Roles are assigned to like a user (ADR 0025).
_Avoid_: Agent (for the field), delegate, impersonator

**Policy**:
A Module's YAML in its core's `policies/`, embedded in the binary and checked against its Rust types when it loads: a resource's rules (what is denied or allowed, to which roles, on which condition), its Scopes, and its default Grants (ADR 0040).
_Avoid_: Permission file, ACL

**Role**:
A record in the `access` Module that Grants are made to: a name, which is its id and never changes, and a description. Admins create and delete them (`list_roles`, `create_role`, `delete_role`); `admin` and `user` are built in and can't be deleted, and one a Grant still names can't be deleted until the Grant is revoked. `migrate` creates a role a Default Grant names when it first applies that Grant, and one an Assignment names can't be deleted until it is unassigned.
_Avoid_: Group, permission set

**Assignment**:
A Role given to a subject (the token's `sub`), signed in yet or not, in the `access` Module: a Principal holds `user` and every Role assigned to its subject. Admins assign and unassign them at runtime (`assign_role`, `unassign_role`), taking effect within the same 5 seconds as a Grant; `user` is never assigned. A **bootstrap admin**, listed in `APP_BOOTSTRAP_ADMINS`, holds `admin` with nothing assigned and can't be unassigned it, and while there is none the last `admin` Assignment can't be removed (ADR 0041).
_Avoid_: Membership, role binding

**Subject**:
Someone Roles can be assigned to, named by the token's `sub`: in the `access` Module, every subject seen signing in, recorded on authentication with the token's `name` and `email` claims when it carries them and when it was last seen (to within an hour, so most requests write nothing), and every subject invited, assigned a Role or listed in `APP_BOOTSTRAP_ADMINS` before it ever has (an Invitation gives its email and name, which a token carrying them replaces). Admins list them with their Roles (`list_subjects`) to pick whom to assign. A record of sightings, not an aggregate: upserted, unversioned, announcing nothing.
_Avoid_: User (that is the reference `users` Module's account), account, member

**Invitation**:
Someone an admin had the Identity Directory create, by email, with the Roles they hold from then on, in the `access` Module (`invite_user`): `pending` until their `sub` first signs in, then `accepted`, or `revoked` before that, which deletes them at the provider and unassigns its Roles. Listing says where a pending invitee is at the provider (waiting, expired, password set, missing); resending mails a fresh temporary password (ADR 0048).
_Avoid_: Sign-up, registration (the reference `users` Module's), invite link

**Identity Directory**:
The identity provider's user store, as `access` reaches it to invite: a port (`IdentityDirectory`) whose one adapter is Amazon Cognito, configured by `COGNITO_USER_POOL_ID`. Without one, inviting is off (`501`) (ADR 0048).
_Avoid_: IdP (for the store; that signs people in), user pool (Cognito's own name)

**App Visibility**:
Which Apps the organisation hides from its SPA, in the `ui-settings` Module (ADR 0052): the ids of their Capabilities, empty for none. Any signed-in user may read it; admins change it. Hiding takes an App out of the shell and leaves its operations and Tools answering.
_Avoid_: feature flag, app permission

**Theme**:
The organisation's one set of overrides of the SPA's CSS variables, in the `ui-settings` Module (ADR 0051, 0052): `light` and `dark` colours and `shared` radius, fonts and shadows, each by variable name without the `--`, empty for the defaults. Anyone may read it, so the SPA applies it before sign-in; admins change it, and the SPA applies it at runtime with no rebuild.
_Avoid_: skin, branding (which would include logos), stylesheet

**Connection**:
Another system an app calls, in the `connections` Module (ADR 0050): a module declares it in code (`connections_api::Declaration`: a key, a label, an auth style, named fields, a health check), `migrate` records it, and an admin gives it a URL, field values and secrets. A Connection no module declares any more is retired, keeping its values. Its secrets are sealed (AES-256-GCM, envelope encryption) behind a **Key Provider** (`KeyProvider`, whose first adapter reads `CONNECTIONS_MASTER_KEY`), and read back only as whether, when and by whom each is set.
_Avoid_: Integration (the Area that will list them), credential store, secret (for the whole Connection)

**Grant**:
A Role given an action on a resource, within a Scope or on any row. It only allows. Stored by the `access` Module, where admins make and revoke them at runtime; a Grant its Module's policies no longer have (a later release removed its action or scope) is stale, listed as such and skipped by the rule set.
_Avoid_: Permission, entitlement

**Scope**:
A named condition on a resource's rows (`author`: the note's author is the Principal), which a Grant can pair with any role. A derived role whose `parentRoles` is `["*"]`.
_Avoid_: Filter (for its name), row rule

**Default Grant**:
A Grant a Module's `policies/default_grants.yaml` declares, which `migrate` applies once, as `System`, recording its key (Module, role, resource, action, Scope) in `access`, and creating its Role first if none has that name. A revoked one stays revoked, and its Role, once an admin deletes it, stays deleted; one added in a later release is granted by that release's `migrate`.
_Avoid_: Seed (seeds don't run in production), built-in permission

**Revision**:
The counter `access` bumps in the unit of work of every change to the Grants or Roles. Each server instance polls it every 5 seconds and, when it has moved, rebuilds its rule set from every Module's policies and every Grant, and swaps it in whole.
_Avoid_: Version (that is a root's), generation

**Catalog**:
What admins grant from (`get_access_catalog`): every Module's resources, each action with the operations performing it and whether anything in force could allow it, and each resource's Scopes, each with a label for people from its Module's `labels.yaml` (or its name in words). Built from the loaded policies and `OPERATIONS`, never stored.
_Avoid_: Permission list, schema

**Plan**:
What the rule set answers for a Principal's action: `Allowed`, `Denied`, or `Where(filter)`, the conditions left once the Principal's roles are known, checked against a loaded row or pushed into a list's query. A list's repository takes it as `Rows` (`All` or `Where(filter)`), never `Denied`: the service has refused that already.
_Avoid_: Decision (for a `Where`), verdict

## Assistant

**Assistant**:
The platform's `assistant` Module and the chat it serves (Spec 0012): a model that acts in the app as the signed-in user, through the same Tools `/mcp` offers, so it can do exactly what that user can. On only while a model is configured (`APP_AGENT_MODEL`: an Anthropic model id with an Anthropic credential set, else a Bedrock model id) and the user holds `chat` on the `assistant` resource, granted to `user` by default; the SPA shows its page and link only then, as the status operation (`get_assistant_status`) says. Its operations are REST-only. The model sits behind one seam, `ChatModel`: Anthropic's API or Bedrock in production, a scripted Fake in tests.
_Avoid_: Agent (an MCP client outside the app), bot, copilot

**Conversation**:
An Aggregate Root of the Assistant: a chat between one signed-in user, its owner (the subject of the token that started it), and the Assistant. It owns its Messages as Child Entities, each the owner's text, the Assistant's text, why a Turn failed, or the Tool calls the Assistant asked for, each recorded with the Tool's name, its arguments, its status (`ran`, `awaiting_approval`, `approved`, `rejected`) and its result or error body. Untitled until the owner's first message, whose start becomes its title. Only its owner may list, open or delete it: an admin included, anyone else is answered `404`.
_Avoid_: Chat (the Assistant's screen), thread, session (a sign-in)

**Turn**:
What one message of a Conversation's owner sets off (ADR 0045): the owner's message is stored, then the model is sent the system prompt, the Conversation's latest messages and every Tool, and loops (its words, the reads it asks for, the model again) until it answers in words, asks for a write, or reaches a limit (`APP_AGENT_MAX_TOOL_CALLS`, `APP_AGENT_MAX_OUTPUT_TOKENS`). Its events stream to the owner as `text/event-stream`; each message is stored as it is posted, so a Turn runs to its end even if no one reads the stream. A model failure, or the owner's token refused mid-Turn, ends it with an error message, shown to the owner and never sent to the model.
_Avoid_: Request, run, exchange

**Pending tool call**:
A Tool call the model asked for whose operation isn't a `GET`, so a Turn doesn't run it: it is stored `awaiting_approval`, the stream names it and its arguments, and the Turn ends there until the owner approves or rejects it. Several asked for in one step are all pending. The owner approves (it runs, once, under an `idempotency_key` derived from its id) or rejects (the model reads "the user declined this action") each; the Turn goes on once none of its step is pending. A new message rejects any still pending. Its owner is shown its Proposal.
_Avoid_: Draft action, proposal (that is what it is shown as)

**Proposal**:
What a Pending tool call would do, in its owner's terms, as the server builds it from the call's operation and stored arguments, never from the model's words: its action (the operation id in sentence case), its target (the record it acts on, read as the owner and named), and the business data it sends (no headers, path parameters, versions or ids), each changed value beside its previous one. Approval defends against prompt injection only if what the owner approves is exactly the call that runs.
_Avoid_: Approval text, description

## The UI

**App**:
A Capability's screens as the SPA presents them, with its own icon and entry in the shell's registry (`frontend/src/shell/capabilities.ts`, keyed by the Capability's id), switcher, launcher and Go to (ADR 0046, 0047). Each Capability has one App, apart from backend-only ones, whose `capability.yaml` says `app: false` (`assistant`, ADR 0052); an admin may also hide an App from everyone (Admin › UI settings › App visibility), which takes it out of the shell but leaves its operations and Tools answering; an App may show data another Capability owns, by linking to, embedding or copying it, without changing who owns it. The platform's own screens (`access`) are tools kept apart from the Apps, not Apps of the suite.
_Avoid_: Module (for an App), child app, sub-app

**Area**:
One function of an App, at its own route under the App's path and its own entry in the App's sidebar (CRM › Contacts). Navigation is never deeper: a record is a page inside its Area, not an Area. Each Area needs one action, a resource's as its Module's policies name it (Contacts needs `contact` / `list`): a user is shown the Areas whose action they hold, and the Apps with at least one. Hiding an Area is a convenience: the server still refuses its operations.
_Avoid_: Tab, section, sub-function

## The reference Capability

The template's reference code (`crates/reference/`), named here so its Concepts have terms; an app's own are in its `GLOSSARY.md`.

**User**:
An account in the reference `users` Module: an email and a display name, registered by the person it names (`register_user`). Deleting it leaves its id naming nobody; each Module holding it decides what that means for its own data.
_Avoid_: Subject (the `access` Module's), member

**Note**:
An Aggregate Root of the reference `notes` Module: a title, a body and a checklist of Items (its Child Entities), written by one User, its author, and archived to make it read-only.
_Avoid_: Document, post

## Testing

**Integration Test**:
The default test style: exercises a Module through its `Endpoints` and every real Layer against real dependencies run locally (the development database server, a fresh database per test), starting from the Module's Seed, or against Fakes where a dependency can't run locally. Contrast with an inline unit test, reserved for pure logic with many possible states.

**Driver**:
The only code in a Module's tests that knows HTTP: it exposes domain verbs and returns responses or refusals, so tests speak the domain.

**Test Template**:
A database a test binary migrates and seeds once per run, from which each of its tests gets a fresh copy (ADR 0031).
_Avoid_: Fixture database, template (alone, which means the repository)

**Seed**:
A Module's deterministic, well-known dataset: named entities with stable ids and fixed timestamps, built through the domain's own constructors and saved through the real Repository. Tests start from a Seed and refer to its entities by name. A Module seeds only data it owns; what other Modules may know of its Seed is described in its Module API, and a Seed names another Module's Seed data only through that.
_Avoid_: Fixtures

**Fake**:
A hand-written, in-memory implementation of an interface, used in tests in place of a real external dependency that can't run locally (e.g. a mail server). The database always can, so a Repository is never faked. A Fake is behaviour, not a recorded script: distinct from a mock.

**Journey**:
One test that walks a path across Modules on the composed Server (every registered Module, the real Worker, real auth, nothing stubbed), asserting at each step, to check that the Modules fit together. Rules are tested by a Module's own Integration Tests; a path within one Module is one of those, not a Journey.

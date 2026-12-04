# Each Capability declares its Domain Graph, and the build checks it in

Status: accepted (ticket 0083 built it, revisited after 0086's search Module; see "Revisited" below). Extends [ADR 0034](0034-every-api-operation-is-an-mcp-tool-generated-from-the-spec.md): the spec says what an agent can *do*; the Domain Graph says what the things it acts on *are* and how they relate. Extends [ADR 0047](0047-a-capability-owns-its-modules-and-each-app-shows-what-its-user-may-use.md): a Capability's `capability.yaml` gains its concepts.

Agents working on an instance of this template, whether coding in the repo or calling it over MCP, learn the domain today from prose: `GLOSSARY.md`, ADRs, and module code. The facts they need most (which aggregates exist, which Module owns each, which topic carries it, which operations act on it, how it refers to others) are spread across `capability.yaml`, `Cargo.toml` metadata, migrations, the spec and the glossary, and nothing keeps them consistent.

**Each Module declares its Concepts and Relations in its `capability.yaml` entry**, beside what it already declares:

```yaml
concepts:
  Note:
    aggregate: true          # an Aggregate Root with a Topic (ADR 0012)
    topic: notes.note.v1     # the Topic's full name; its publisher owns the Concept
    glossary: Note           # term in GLOSSARY.md or docs/platform/glossary.md
    relations:
      authored_by:
        to: User                   # <capability>/<Concept>; a bare name is in this Capability
        via: author_id             # field on Note's Published Record
        cardinality: many-to-one
        inverse: authored          # how the edge reads from User's side
```

**The Module that holds the id declares the relation.** `notes` holds `author_id`, so `notes` declares `authored_by`, and `users` declares nothing. This follows the direction the data already points, like a foreign key, but never implies one (ADR 0002).
- `to:` names the target as `<capability>/<Concept>`, so two Capabilities may each have a `Customer`. A bare name is a Concept in the same Capability.
- `via:` names the field on the declaring Module's Published Record that carries the id. It ties the relation to a supported field, and lets the Instance Graph (ADR 0057) derive the edge from the declaration with no code per relation.
- `inverse:` names the edge read from the target's side, so agents can walk it either way without the target declaring anything.
- Many-to-many is a Concept of its own (an Assignment, a Membership) with two many-to-one relations, not a list field.

**`make check-graph` checks every relation:**
- the target Concept exists.
- the `via` field exists on the Published Record and is a `Uuid`, or `Option<Uuid>` for an optional relation.
- the target's Capability is one the declaring Module already depends on through its `-api` crate (ADR 0017), so the graph never invents a dependency the code doesn't have.

When a target Concept is removed or renamed, the referencing Capability's check fails. As with Published Views, a breaking change is never silent.

**`make graph` generates `docs/domain-graph.json`** by merging those declarations with what the build already knows: each Concept's Topic and event types, the operations whose request or response carries it (from the dumped spec), its glossary definition, and the ADRs that cite it. It also renders `docs/domain-graph.md` as a Mermaid diagram for people. Both are checked in, like `frontend/openapi.json`.

**`make check-graph` fails when either is stale**, or when a declaration is wrong: a relation to an unknown Concept, a glossary term that doesn't exist, an aggregate without a Topic, a Topic without a declared Concept. It runs in `make check`, CI and `make check-changed` (for `capability.yaml`, `crates/` and glossary changes).

**The format is plain JSON with a published schema**, not RDF or JSON-LD. Agents read JSON fluently and the template takes no ontology dependency. `@context` can be added later without changing the shape.

**The graph is also served**: a public-to-signed-in-users operation `describe_domain` returns it, so it is an MCP tool (ADR 0034) and an outside agent can learn the domain before it calls anything else.

**`make init` starts an app with the graph of the modules it keeps**, and the `new-module` skill and `make new-module` scaffold an empty `concepts:` block.

## Considered options

- **Leave it in prose** (today). Free, but agents re-derive the model each session and get it wrong where docs drift.
- **Derive it entirely from code** (migrations, event structs, spec). Nothing to declare, but relations between Modules are plain `uuid`s with no foreign key, so the edges that matter most are invisible to any derivation.
- **An ontology language (OWL, RDF, SHACL).** Expressive, but heavy for a template and unfamiliar to most teams. JSON with a schema covers what agents use.
- **Declare it in Rust** (attributes on aggregates). Type-checked, but it scatters the model across crates and needs a build to read. YAML beside the Capability keeps one place to look, and the check catches errors.

## Consequences

- Agents get one machine-readable map of the domain, and `crates/AGENTS.md` and the root `AGENTS.md` point to it.
- Every new Concept or Relation is a `capability.yaml` edit, which `make check-graph` enforces.
- The graph's Concept and Relation names are the type system for the Knowledge Graph (ADR 0057).
- The glossary gains Concept, Relation and Domain Graph.

## Revisited after ticket 0086

The search Module (ADR 0058) settled how a cross-cutting reader learns about other Modules' roots, and the graph follows it:

- **Nothing is published for the graph.** A Concept's Published Record is the entity of a Topic its Module already publishes, and `via` names a field of that entity (`author_id` on `notes_api::events::v1::Note`). A root with no Topic (the `access` Subject) is a Concept with `module:` named and no `via` to offer: it can be a relation's target, never its source, until it has a Topic for its own reasons.
- **A Concept's owner is its Topic's publisher**, read from the Topic's `source`, so a Capability holding several Modules (the reference `notes` one holds `users` and `notes`) needs no `module:` for its aggregates. `to: User` from `notes` is bare because `users` is in the same Capability.
- **Mappers over the graph are pure functions in `-api` crates**, like `SearchMapper`, and are registered in the server. The Instance Graph (ADR 0057) derives an edge from a declaration's `via` with no code per relation.
- **The graph covers the registered Modules only**, as `crates/server/src/modules.rs` lists them: after `make init` the reference Capability is off the server and out of the graph.
- **`make check-graph` reads the source**, not a running build: Topics from `topic!` in each `-api`'s `events.rs`, field types from the entity's struct, dependencies from the core's `Cargo.toml`, operations from `frontend/openapi.json` (which `make check-spec` keeps current). An operation carries a Concept when a schema of its request or success response names it (`NoteResponse`, `ListResult_NoteResponse`), or, with no schema, its id does (`delete_note`).

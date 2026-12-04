# Each Capability declares its Domain Graph, and the build checks it in

Status: proposed (ticket 0083 builds it). Extends [ADR 0034](0034-every-api-operation-is-an-mcp-tool-generated-from-the-spec.md): the spec says what an agent can *do*; the Domain Graph says what the things it acts on *are* and how they relate. Extends [ADR 0047](0047-a-capability-owns-its-modules-and-each-app-shows-what-its-user-may-use.md): a Capability's `capability.yaml` gains its concepts.

Agents working on an instance of this template, whether coding in the repo or calling it over MCP, learn the domain today from prose: `GLOSSARY.md`, ADRs, and module code. The facts they need most (which aggregates exist, which Module owns each, which topic carries it, which operations act on it, how it refers to others) are spread across `capability.yaml`, `Cargo.toml` metadata, migrations, the spec and the glossary, and nothing keeps them consistent.

**Each Module declares its Concepts and Relations in its `capability.yaml` entry**, beside what it already declares:

```yaml
concepts:
  Note:
    aggregate: true          # an Aggregate Root with a Topic (ADR 0012)
    topic: notes.note
    glossary: Note           # term in GLOSSARY.md or docs/platform/glossary.md
    relations:
      authored_by: { to: User, cardinality: many-to-one }
```

A relation may point at a Concept in another Capability, by name. It never implies a foreign key (ADR 0002).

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

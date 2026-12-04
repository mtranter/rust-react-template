#!/usr/bin/env python3
"""The Domain Graph (ADR 0056): each registered Module's Concepts and Relations, from its
Capability's `capability.yaml`, merged with what the build already knows: each Concept's Topic
and event types (`topic!` in the Module's `-api`), the operations carrying it (the checked-in
`frontend/openapi.json`), its glossary definition and the ADRs citing it.

  domain-graph.py           writes docs/domain-graph.json, its schema, and docs/domain-graph.md
  domain-graph.py --check   fails on a wrong declaration or a stale file, writing nothing

It reads the source, not a build, so it runs in seconds. A Module is registered when
`crates/server/src/modules.rs` calls its `module(..)`; a Capability is in the graph when one
of its Modules is.
"""

import json
import re
import sys
from pathlib import Path

import yaml

ROOT = Path(__file__).resolve().parent.parent
JSON_OUT = ROOT / "docs/domain-graph.json"
SCHEMA_OUT = ROOT / "docs/domain-graph.schema.json"
MD_OUT = ROOT / "docs/domain-graph.md"
GLOSSARIES = [ROOT / "GLOSSARY.md", ROOT / "docs/platform/glossary.md"]
ADRS = [ROOT / "docs/adr", ROOT / "docs/platform/adr"]
CARDINALITIES = ["many-to-one", "one-to-one"]
IDENT = re.compile(r"^[A-Z][A-Za-z0-9]*$")
EDGE = re.compile(r"^[a-z][a-z0-9_]*$")

errors = []


def fail(message):
    errors.append(message)


def rel(path):
    return str(path.relative_to(ROOT))


def module_dirs():
    """Every Module crate's folder (holding `core/`), by its core's package name."""
    found = {}
    for core in sorted(ROOT.glob("crates/*/*/core/Cargo.toml")) + sorted(
        ROOT.glob("crates/capabilities/*/*/core/Cargo.toml")
    ):
        match = re.search(r'^name = "([^"]+)"', core.read_text(), re.M)
        if match:
            found[match.group(1)] = core.parent.parent
    return found


def registered_modules():
    source = (ROOT / "crates/server/src/modules.rs").read_text()
    body = re.search(r"fn modules\(\) -> Vec<Module> \{(.*?)\n    \}", source, re.S)
    return re.findall(r"\b([a-z_][a-z0-9_]*)::module\(", body.group(1) if body else "")


def capability_file(module_dir):
    """The `capability.yaml` above a Module: in its own folder (the platform's) or its parent."""
    for candidate in (module_dir / "capability.yaml", module_dir.parent / "capability.yaml"):
        if candidate.exists():
            return candidate
    return None


def topics_of(module_dir):
    """Each `topic!` in the Module's `-api`: its name, source, entity and event types."""
    events = module_dir / "api/src/events.rs"
    if not events.exists():
        return []
    source = events.read_text()
    found = []
    for block in re.finditer(r"topic!\s*\{(.*?)\n\s*\}\s*\n\s*\}", source, re.S):
        text = block.group(1)
        name = re.search(r'pub topic \w+\("([^"]+)"\)', text)
        if not name:
            continue
        found.append(
            {
                "name": name.group(1),
                "source": re.search(r'source:\s*"/([^"]+)"', text).group(1),
                "entity": re.search(r"entity:\s*(\w+)", text).group(1),
                "eventTypes": re.findall(r'=>\s*\w+(?:\([^)]*\))?:\s*"([^"]+)"', text),
                "fields": fields_of(source, re.search(r"entity:\s*(\w+)", text).group(1)),
                "path": rel(events),
            }
        )
    return found


def fields_of(source, struct):
    match = re.search(r"pub struct " + struct + r"\s*\{(.*?)\n    \}", source, re.S)
    if not match:
        return {}
    return {
        name: kind.strip()
        for name, kind in re.findall(r"^\s*pub (\w+):\s*([^\n]+?),\s*$", match.group(1), re.M)
    }


def api_dependencies(module_dir):
    manifest = (module_dir / "core/Cargo.toml").read_text()
    shipped = re.split(r"^\[(?:dev-dependencies|features|build-dependencies)\]", manifest, flags=re.M)[0]
    return set(re.findall(r"^([a-z0-9-]+)-api(?:\.workspace| *=)", shipped, re.M))


def glossary_terms():
    terms = {}
    for path in GLOSSARIES:
        if not path.exists():
            continue
        lines = path.read_text().splitlines()
        for i, line in enumerate(lines):
            match = re.match(r"^\*\*(.+?)\*\*:\s*$", line)
            if match and i + 1 < len(lines):
                terms[match.group(1)] = {"definition": lines[i + 1].strip(), "source": rel(path)}
    return terms


def adr_files():
    return [p for d in ADRS if d.exists() for p in sorted(d.glob("[0-9]*.md"))]


def operations():
    spec = json.loads((ROOT / "frontend/openapi.json").read_text())
    ops = []
    for path, methods in spec["paths"].items():
        for method, op in methods.items():
            refs = set()

            def walk(node):
                if isinstance(node, dict):
                    for key, value in node.items():
                        if key == "$ref":
                            refs.add(value.rsplit("/", 1)[-1].removeprefix("ListResult_"))
                        else:
                            walk(value)
                elif isinstance(node, list):
                    for value in node:
                        walk(value)

            walk(op.get("requestBody", {}))
            walk({k: v for k, v in op.get("responses", {}).items() if k.startswith("2")})
            ops.append({"id": op["operationId"], "method": method.upper(), "path": path, "schemas": refs})
    return ops


def snake(name):
    return re.sub(r"(?<!^)(?=[A-Z])", "_", name).lower()


def carries(op, concept):
    shape = re.compile("^" + concept + r"(Summary)?(Response|Request|Input)?$")
    if op["schemas"]:
        return any(shape.match(s) for s in op["schemas"])
    return op["id"].endswith("_" + snake(concept))


def build():
    dirs = module_dirs()
    registered = registered_modules()
    by_ident = {name.replace("-", "_"): name for name in dirs}
    modules = {}
    for ident in registered:
        name = by_ident.get(ident)
        if name is None:
            fail(f"crates/server/src/modules.rs: registers `{ident}`, which is no Module crate")
            continue
        modules[name] = dirs[name]

    capabilities = {}
    for name, folder in modules.items():
        cap_file = capability_file(folder)
        if cap_file is None:
            fail(f"{rel(folder)}: no capability.yaml above it")
            continue
        doc = yaml.safe_load(cap_file.read_text()) or {}
        cap = capabilities.setdefault(
            doc["id"], {"file": cap_file, "doc": doc, "modules": [], "topics": []}
        )
        cap["modules"].append(name)
        for topic in topics_of(folder):
            topic["module"] = name
            cap["topics"].append(topic)

    terms = glossary_terms()
    adrs = [(p, p.read_text()) for p in adr_files()]
    ops = operations()

    concepts = {}
    for cap_id, cap in sorted(capabilities.items()):
        where = rel(cap["file"])
        declared = cap["doc"].get("concepts")
        if declared is None:
            fail(f"{where}: declares no `concepts:` (`concepts: {{}}` for none)")
            declared = {}
        if not isinstance(declared, dict):
            fail(f"{where}: `concepts` must be a mapping of Concept names")
            continue
        topics = {t["name"]: t for t in cap["topics"]}
        claimed = set()
        for cname, c in declared.items():
            at = f"{where}: concept `{cname}`"
            c = c or {}
            if not IDENT.match(str(cname)):
                fail(f"{at}: a Concept's name is PascalCase")
            unknown = set(c) - {"aggregate", "topic", "module", "glossary", "relations", "description"}
            if unknown:
                fail(f"{at}: `{sorted(unknown)[0]}` is not supported")
            topic = None
            if "topic" in c:
                topic = topics.get(c["topic"])
                if topic is None:
                    fail(f"{at}: topic `{c['topic']}` is no Topic its Capability's registered Modules publish")
                else:
                    claimed.add(topic["name"])
            if c.get("aggregate") and "topic" not in c:
                fail(f"{at}: an aggregate has a Topic (ADR 0012): name it in `topic:`")
            module = topic["module"] if topic else c.get("module")
            if module is None:
                fail(f"{at}: names neither a `topic:` nor the `module:` that owns it")
            elif module not in cap["modules"]:
                fail(f"{at}: module `{module}` is no registered Module of the `{cap_id}` Capability")
            if topic and "module" in c and c["module"] != topic["module"]:
                fail(f"{at}: `module: {c['module']}` but its Topic is published by `{topic['module']}`")
            term = c.get("glossary", cname)
            definition = terms.get(term)
            if definition is None:
                fail(f"{at}: glossary term `{term}` is in neither GLOSSARY.md nor docs/platform/glossary.md")
            cited = sorted(
                p.name.split("-")[0]
                for p, text in adrs
                if (topic and topic["name"].rsplit(".", 1)[0] in text)
                or f"`{cname}`" in text
                or f"**{term}**" in text
            )
            concepts[f"{cap_id}/{cname}"] = {
                "id": f"{cap_id}/{cname}",
                "name": cname,
                "capability": cap_id,
                "module": module,
                "aggregate": bool(c.get("aggregate", False)),
                "description": c.get("description") or (definition or {}).get("definition", ""),
                "glossary": {"term": term, "source": (definition or {}).get("source")},
                "topic": None
                if topic is None
                else {"name": topic["name"], "eventTypes": topic["eventTypes"], "entity": topic["entity"]},
                "operations": sorted(o["id"] for o in ops if carries(o, cname)),
                "adrs": cited,
                "relations": [],
                "inverses": [],
                "_declared": (at, c.get("relations") or {}, topic),
            }
        for t in topics:
            if t not in claimed:
                fail(f"{where}: Topic `{t}` ({topics[t]['path']}) is no Concept's: declare one with `topic: {t}`")

    for cid, concept in concepts.items():
        at, relations, topic = concept.pop("_declared")
        if not isinstance(relations, dict):
            fail(f"{at}: `relations` must be a mapping")
            continue
        for rname, r in relations.items():
            rat = f"{at}, relation `{rname}`"
            r = r or {}
            if not EDGE.match(str(rname)):
                fail(f"{rat}: a relation's name is snake_case")
            unknown = set(r) - {"to", "via", "cardinality", "inverse"}
            if unknown:
                fail(f"{rat}: `{sorted(unknown)[0]}` is not supported")
            missing = [k for k in ("to", "via", "cardinality", "inverse") if k not in r]
            if missing:
                fail(f"{rat}: `{missing[0]}` is required")
                continue
            target = r["to"] if "/" in r["to"] else f"{concept['capability']}/{r['to']}"
            if target not in concepts:
                fail(f"{rat}: `{r['to']}` is no Concept of a registered Capability")
                continue
            if r["cardinality"] not in CARDINALITIES:
                fail(f"{rat}: cardinality is one of {', '.join(CARDINALITIES)} (many-to-many is a Concept of its own)")
            if not EDGE.match(str(r["inverse"])):
                fail(f"{rat}: `inverse` is snake_case")
            if topic is None:
                fail(f"{rat}: `via` names a field of the Concept's Published Record, and it has no `topic:`")
            else:
                kind = topics_fields(topic).get(r["via"])
                if kind is None:
                    fail(f"{rat}: `{r['via']}` is no field of `{topic['entity']}` ({topic['path']})")
                elif kind not in ("Uuid", "Option<Uuid>"):
                    fail(f"{rat}: `{r['via']}` is `{kind}`, not `Uuid` or `Option<Uuid>`")
            owner = concepts[target]["module"]
            if owner and owner != concept["module"] and owner not in api_dependencies(module_dirs()[concept["module"]]):
                fail(f"{rat}: `{concept['module']}` doesn't depend on `{owner}-api`, so it can't hold `{owner}`'s ids")
            optional = topic is not None and topics_fields(topic).get(r["via"]) == "Option<Uuid>"
            concept["relations"].append(
                {
                    "name": rname,
                    "to": target,
                    "via": r["via"],
                    "cardinality": r["cardinality"],
                    "optional": optional,
                    "inverse": r["inverse"],
                }
            )
            concepts[target]["inverses"].append(
                {"name": r["inverse"], "from": cid, "relation": rname, "cardinality": r["cardinality"]}
            )

    for concept in concepts.values():
        concept["relations"].sort(key=lambda r: r["name"])
        concept["inverses"].sort(key=lambda r: (r["from"], r["name"]))

    return {
        "$schema": "./domain-graph.schema.json",
        "about": "The Domain Graph (ADR 0056): generated by `make graph` from each Capability's capability.yaml; never edit it by hand.",
        "capabilities": [
            {
                "id": cap_id,
                "label": cap["doc"].get("label", cap_id),
                "modules": sorted(cap["modules"]),
                "concepts": sorted(c["id"] for c in concepts.values() if c["capability"] == cap_id),
            }
            for cap_id, cap in sorted(capabilities.items())
        ],
        "concepts": [concepts[k] for k in sorted(concepts)],
    }


def topics_fields(topic):
    return topic["fields"]


SCHEMA = {
    "$schema": "https://json-schema.org/draft/2020-12/schema",
    "$id": "domain-graph.schema.json",
    "title": "Domain Graph",
    "description": "Each registered Capability's Concepts and the Relations between them (ADR 0056).",
    "type": "object",
    "required": ["capabilities", "concepts"],
    "properties": {
        "$schema": {"type": "string"},
        "about": {"type": "string"},
        "capabilities": {
            "type": "array",
            "items": {
                "type": "object",
                "required": ["id", "label", "modules", "concepts"],
                "properties": {
                    "id": {"type": "string"},
                    "label": {"type": "string"},
                    "modules": {"type": "array", "items": {"type": "string"}},
                    "concepts": {"type": "array", "items": {"$ref": "#/$defs/conceptId"}},
                },
            },
        },
        "concepts": {"type": "array", "items": {"$ref": "#/$defs/concept"}},
    },
    "$defs": {
        "conceptId": {"type": "string", "pattern": "^[a-z][a-z0-9-]*/[A-Z][A-Za-z0-9]*$"},
        "concept": {
            "type": "object",
            "required": ["id", "name", "capability", "module", "aggregate", "glossary", "topic", "operations", "relations", "inverses"],
            "properties": {
                "id": {"$ref": "#/$defs/conceptId"},
                "name": {"type": "string"},
                "capability": {"type": "string"},
                "module": {"type": "string", "description": "The Module that owns it."},
                "aggregate": {"type": "boolean", "description": "An Aggregate Root with a Topic."},
                "description": {"type": "string"},
                "glossary": {
                    "type": "object",
                    "properties": {"term": {"type": "string"}, "source": {"type": "string"}},
                },
                "topic": {
                    "type": ["object", "null"],
                    "properties": {
                        "name": {"type": "string"},
                        "entity": {"type": "string", "description": "Its Published Record's type."},
                        "eventTypes": {"type": "array", "items": {"type": "string"}},
                    },
                },
                "operations": {"type": "array", "items": {"type": "string"}, "description": "Operation ids (MCP tool names) whose request or response carries it."},
                "adrs": {"type": "array", "items": {"type": "string"}},
                "relations": {
                    "type": "array",
                    "items": {
                        "type": "object",
                        "required": ["name", "to", "via", "cardinality", "inverse"],
                        "properties": {
                            "name": {"type": "string"},
                            "to": {"$ref": "#/$defs/conceptId"},
                            "via": {"type": "string", "description": "The Published Record's field holding the target's id."},
                            "cardinality": {"enum": CARDINALITIES},
                            "optional": {"type": "boolean"},
                            "inverse": {"type": "string"},
                        },
                    },
                },
                "inverses": {
                    "type": "array",
                    "description": "Relations other Concepts declare to this one, read from its side.",
                    "items": {
                        "type": "object",
                        "required": ["name", "from", "relation", "cardinality"],
                        "properties": {
                            "name": {"type": "string"},
                            "from": {"$ref": "#/$defs/conceptId"},
                            "relation": {"type": "string"},
                            "cardinality": {"enum": CARDINALITIES},
                        },
                    },
                },
            },
        },
    },
}


def mermaid_id(cid):
    return re.sub(r"[^A-Za-z0-9]", "_", cid)


def markdown(graph):
    out = [
        "# Domain Graph",
        "",
        "Generated by `make graph` from each Capability's `capability.yaml` (ADR 0056); never edit it by hand. "
        "The machine-readable graph is [`domain-graph.json`](domain-graph.json), also served by `describe_domain`.",
        "",
        "```mermaid",
        "flowchart LR",
    ]
    for cap in graph["capabilities"]:
        out.append(f'  subgraph {mermaid_id(cap["id"])}["{cap["label"]}"]')
        for cid in cap["concepts"]:
            out.append(f'    {mermaid_id(cid)}["{cid.split("/")[1]}"]')
        out.append("  end")
    for concept in graph["concepts"]:
        for r in concept["relations"]:
            out.append(
                f'  {mermaid_id(concept["id"])} -->|"{r["name"]} / {r["inverse"]}"| {mermaid_id(r["to"])}'
            )
    out += ["```", ""]
    for concept in graph["concepts"]:
        out.append(f"## {concept['id']}")
        out.append("")
        if concept["description"]:
            out += [concept["description"], ""]
        kind = "Aggregate Root" if concept["aggregate"] else "Concept"
        out.append(f"- {kind}, owned by `{concept['module']}`")
        if concept["topic"]:
            types = ", ".join(f"`{t}`" for t in concept["topic"]["eventTypes"])
            out.append(f"- Topic `{concept['topic']['name']}` ({types})")
        if concept["operations"]:
            out.append("- Operations: " + ", ".join(f"`{o}`" for o in concept["operations"]))
        for r in concept["relations"]:
            out.append(f"- `{r['name']}` → {r['to']} via `{r['via']}` ({r['cardinality']})")
        for r in concept["inverses"]:
            out.append(f"- `{r['name']}` ← {r['from']} (its `{r['relation']}`)")
        if concept["adrs"]:
            out.append("- ADRs: " + ", ".join(concept["adrs"]))
        out.append("")
    return "\n".join(out)


def main():
    check = "--check" in sys.argv[1:]
    graph = build()
    files = {
        JSON_OUT: json.dumps(graph, indent=2) + "\n",
        SCHEMA_OUT: json.dumps(SCHEMA, indent=2) + "\n",
        MD_OUT: markdown(graph),
    }
    if errors:
        print("\n".join(errors), file=sys.stderr)
        sys.exit(1)
    if check:
        stale = [rel(p) for p, text in files.items() if not p.exists() or p.read_text() != text]
        if stale:
            print(f"{', '.join(stale)}: stale: run 'make graph' and commit it", file=sys.stderr)
            sys.exit(1)
        return
    for path, text in files.items():
        path.write_text(text)
    print(f"wrote {', '.join(rel(p) for p in files)}")


if __name__ == "__main__":
    main()

//! The Domain Graph (ADR 0056): each registered Module's Concepts and Relations, from its
//! Capability's `capability.yaml`, merged with what the build knows: each Concept's Topic and
//! event types, the operations carrying it (the spec, as `dump-spec` writes it), its glossary
//! definition and the ADRs citing it.
//!
//!   domain-graph           writes docs/domain-graph.json, its schema, and docs/domain-graph.md
//!   domain-graph --check   fails on a wrong declaration or a stale file, writing nothing
//!
//! Like `dump-spec`, it needs no database. It reads the repo's files from the workspace root.

use app_events::PublishedTopic;
use saphyr::{LoadableYamlNode, ScalarOwned, YamlOwned};
use serde_json::{Value, json};
use server::Registered;
use std::collections::{BTreeMap, BTreeSet};
use std::fs;
use std::path::{Path, PathBuf};

const CARDINALITIES: &[&str] = &["many-to-one", "one-to-one"];
const CONCEPT_KEYS: &[&str] = &[
    "aggregate",
    "topic",
    "module",
    "glossary",
    "relations",
    "description",
];
const RELATION_KEYS: &[&str] = &["to", "via", "cardinality", "inverse"];

fn root() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

fn read(path: &Path) -> String {
    fs::read_to_string(path).unwrap_or_default()
}

fn rel(path: &Path) -> String {
    let root = fs::canonicalize(root()).unwrap();
    let path = fs::canonicalize(path).unwrap_or(path.to_path_buf());
    path.strip_prefix(&root)
        .unwrap_or(&path)
        .display()
        .to_string()
}

fn glob(dir: &Path, depth: usize, file: &str) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return found;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for entry in entries {
        if depth == 0 {
            if entry.file_name().is_some_and(|n| n == file) {
                found.push(entry);
            }
        } else if entry.is_dir() {
            found.extend(glob(&entry, depth - 1, file));
        }
    }
    found
}

fn package_name(manifest: &Path) -> Option<String> {
    read(manifest).lines().find_map(|line| {
        line.strip_prefix("name = \"")
            .and_then(|rest| rest.strip_suffix('"'))
            .map(str::to_owned)
    })
}

/// Every Module's folder (holding `core/` and `api/`), by its core's package name, and its
/// `-api`'s package name to the same folder.
fn module_dirs() -> (BTreeMap<String, PathBuf>, BTreeMap<String, PathBuf>) {
    let crates = root().join("crates");
    let mut cores = BTreeMap::new();
    let mut apis = BTreeMap::new();
    let manifests = glob(&crates, 3, "Cargo.toml").into_iter().chain(glob(
        &crates.join("capabilities"),
        4,
        "Cargo.toml",
    ));
    for manifest in manifests {
        let folder = manifest.parent().unwrap();
        let module = folder.parent().unwrap().to_path_buf();
        let Some(name) = package_name(&manifest) else {
            continue;
        };
        match folder.file_name().and_then(|n| n.to_str()) {
            Some("core") => cores.insert(name, module),
            Some("api") => apis.insert(name.replace('-', "_"), module),
            _ => None,
        };
    }
    (cores, apis)
}

fn capability_file(module: &Path) -> Option<PathBuf> {
    [
        module.join("capability.yaml"),
        module.join("../capability.yaml"),
    ]
    .into_iter()
    .find(|p| p.exists())
}

/// The `-api` crates a core depends on in shipped code, by the Module they belong to.
fn api_dependencies(module: &Path) -> BTreeSet<String> {
    let manifest = read(&module.join("core/Cargo.toml"));
    let mut deps = BTreeSet::new();
    let mut shipped = false;
    for line in manifest.lines() {
        if line.starts_with('[') {
            shipped = line == "[dependencies]";
        } else if shipped
            && let Some((name, _)) = line.split_once(['.', ' ', '='])
            && let Some(module) = name.strip_suffix("-api")
        {
            deps.insert(module.to_owned());
        }
    }
    deps
}

/// The fields of a Published Record, `name → type`, from its struct in its `-api`'s source.
fn record_fields(
    entity: &str,
    apis: &BTreeMap<String, PathBuf>,
) -> (BTreeMap<String, String>, String) {
    let mut path = entity.split("::");
    let krate = path.next().unwrap_or_default();
    let name = entity.rsplit("::").next().unwrap_or_default();
    let Some(module) = apis.get(krate) else {
        return (BTreeMap::new(), entity.to_owned());
    };
    for file in rust_files(&module.join("api/src")) {
        let source = read(&file);
        let opening = format!("pub struct {name} {{");
        let Some(start) = source.find(&opening) else {
            continue;
        };
        let mut fields = BTreeMap::new();
        for line in source[start + opening.len()..].lines() {
            let line = line.trim();
            if line == "}" {
                break;
            }
            if let Some((field, kind)) = line
                .strip_prefix("pub ")
                .and_then(|l| l.strip_suffix(','))
                .and_then(|l| l.split_once(": "))
            {
                fields.insert(field.to_owned(), kind.trim().to_owned());
            }
        }
        return (fields, rel(&file));
    }
    (BTreeMap::new(), entity.to_owned())
}

fn rust_files(dir: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let Ok(entries) = fs::read_dir(dir) else {
        return found;
    };
    let mut entries: Vec<_> = entries.flatten().map(|e| e.path()).collect();
    entries.sort();
    for entry in entries {
        if entry.is_dir() {
            found.extend(rust_files(&entry));
        } else if entry.extension().is_some_and(|e| e == "rs") {
            found.push(entry);
        }
    }
    found
}

/// Each glossary term, `**Term**:` on a line of its own, to its definition and file.
fn glossary() -> BTreeMap<String, (String, String)> {
    let mut terms = BTreeMap::new();
    for path in [
        root().join("GLOSSARY.md"),
        root().join("docs/platform/glossary.md"),
    ] {
        let text = read(&path);
        let lines: Vec<_> = text.lines().collect();
        for (i, line) in lines.iter().enumerate() {
            if let Some(term) = line.strip_prefix("**").and_then(|l| l.strip_suffix("**:"))
                && let Some(definition) = lines.get(i + 1)
            {
                terms
                    .entry(term.to_owned())
                    .or_insert((definition.trim().to_owned(), rel(&path)));
            }
        }
    }
    terms
}

fn adrs() -> Vec<(String, String)> {
    let mut found = Vec::new();
    for dir in [root().join("docs/adr"), root().join("docs/platform/adr")] {
        for file in list(&dir) {
            let name = file.file_name().unwrap().to_string_lossy().into_owned();
            if name.ends_with(".md") && name.starts_with(|c: char| c.is_ascii_digit()) {
                found.push((name[..4].to_owned(), read(&file)));
            }
        }
    }
    found
}

fn list(dir: &Path) -> Vec<PathBuf> {
    let mut entries: Vec<_> = fs::read_dir(dir)
        .map(|d| d.flatten().map(|e| e.path()).collect())
        .unwrap_or_default();
    entries.sort();
    entries
}

struct Operation {
    id: String,
    schemas: BTreeSet<String>,
}

fn operations() -> Vec<Operation> {
    let spec: Value =
        serde_json::from_str(&server::spec::<Registered>()).expect("the spec is JSON");
    let mut ops = Vec::new();
    for methods in spec["paths"]
        .as_object()
        .into_iter()
        .flat_map(|p| p.values())
    {
        for op in methods.as_object().into_iter().flat_map(|m| m.values()) {
            let mut schemas = BTreeSet::new();
            refs(&op["requestBody"], &mut schemas);
            for (status, response) in op["responses"].as_object().into_iter().flatten() {
                if status.starts_with('2') {
                    refs(response, &mut schemas);
                }
            }
            ops.push(Operation {
                id: op["operationId"].as_str().unwrap_or_default().to_owned(),
                schemas,
            });
        }
    }
    ops
}

fn refs(node: &Value, found: &mut BTreeSet<String>) {
    match node {
        Value::Object(map) => {
            for (key, value) in map {
                match (key.as_str(), value) {
                    ("$ref", Value::String(r)) => {
                        let name = r.rsplit('/').next().unwrap_or_default();
                        found.insert(name.strip_prefix("ListResult_").unwrap_or(name).to_owned());
                    }
                    _ => refs(value, found),
                }
            }
        }
        Value::Array(items) => items.iter().for_each(|v| refs(v, found)),
        _ => {}
    }
}

fn snake(name: &str) -> String {
    let mut out = String::new();
    for (i, c) in name.chars().enumerate() {
        if c.is_ascii_uppercase() && i > 0 {
            out.push('_');
        }
        out.push(c.to_ascii_lowercase());
    }
    out
}

/// Whether an operation's request or success response names the Concept (`NoteResponse`,
/// `ListResult_NoteSummaryResponse`), or, with no schema, its id ends in it (`delete_note`).
fn carries(op: &Operation, concept: &str) -> bool {
    if op.schemas.is_empty() {
        return op.id.ends_with(&format!("_{}", snake(concept)));
    }
    op.schemas.iter().any(|s| {
        s.strip_prefix(concept).is_some_and(|rest| {
            let rest = rest.strip_prefix("Summary").unwrap_or(rest);
            ["", "Response", "Request", "Input"].contains(&rest)
        })
    })
}

fn is_pascal(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_uppercase()) && s.chars().all(|c| c.is_ascii_alphanumeric())
}

fn is_snake(s: &str) -> bool {
    s.starts_with(|c: char| c.is_ascii_lowercase())
        && s.chars()
            .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit() || c == '_')
}

fn str_of(node: &YamlOwned) -> Option<String> {
    match node {
        YamlOwned::Value(ScalarOwned::String(s)) => Some(s.clone()),
        YamlOwned::Representation(s, ..) => Some(s.clone()),
        _ => None,
    }
}

fn entries(node: Option<&YamlOwned>) -> Option<Vec<(String, YamlOwned)>> {
    match node {
        None | Some(YamlOwned::Value(ScalarOwned::Null)) => Some(Vec::new()),
        Some(YamlOwned::Mapping(map)) => Some(
            map.iter()
                .map(|(k, v)| (str_of(k).unwrap_or_default(), v.clone()))
                .collect(),
        ),
        _ => None,
    }
}

fn get<'a>(map: &'a [(String, YamlOwned)], key: &str) -> Option<&'a YamlOwned> {
    map.iter().find(|(k, _)| k == key).map(|(_, v)| v)
}

struct Topic {
    published: PublishedTopic,
    module: String,
    fields: BTreeMap<String, String>,
    path: String,
    entity: String,
}

struct Capability {
    file: PathBuf,
    label: String,
    concepts: Option<Vec<(String, YamlOwned)>>,
    modules: Vec<String>,
    topics: Vec<Topic>,
}

struct Pending {
    at: String,
    relations: Vec<(String, YamlOwned)>,
    topic: Option<(BTreeMap<String, String>, String, String)>,
}

fn build(errors: &mut Vec<String>) -> Value {
    let (cores, apis) = module_dirs();
    let mut capabilities: BTreeMap<String, Capability> = BTreeMap::new();
    for module in <Registered as server::Composition>::modules() {
        let Some(Ok(policies)) = module.policies() else {
            continue;
        };
        let name = policies.module().to_owned();
        let Some(folder) = cores.get(&name) else {
            errors.push(format!(
                "the registered Module `{name}` has no crate in crates/"
            ));
            continue;
        };
        let Some(file) = capability_file(folder) else {
            errors.push(format!("{}: no capability.yaml above it", rel(folder)));
            continue;
        };
        let doc = YamlOwned::load_from_str(&read(&file))
            .ok()
            .and_then(|mut d| (!d.is_empty()).then(|| d.remove(0)));
        let map = entries(doc.as_ref()).unwrap_or_default();
        let cap = capabilities
            .entry(policies.capability().id.clone())
            .or_insert_with(|| Capability {
                label: policies.capability().label.clone(),
                concepts: match get(&map, "concepts") {
                    None => None,
                    some => entries(some)
                        .or(Some(vec![("".into(), YamlOwned::Value(ScalarOwned::Null))])),
                },
                file: file.clone(),
                modules: Vec::new(),
                topics: Vec::new(),
            });
        cap.modules.push(name.clone());
        for published in module.topics() {
            let (fields, path) = record_fields(published.entity, &apis);
            cap.topics.push(Topic {
                published: *published,
                module: name.clone(),
                fields,
                path,
                entity: published
                    .entity
                    .rsplit("::")
                    .next()
                    .unwrap_or_default()
                    .to_owned(),
            });
        }
    }

    let terms = glossary();
    let adrs = adrs();
    let ops = operations();
    let mut concepts: BTreeMap<String, Value> = BTreeMap::new();
    let mut pending: BTreeMap<String, Pending> = BTreeMap::new();

    for (cap_id, cap) in &capabilities {
        let where_ = rel(&cap.file);
        let declared = match &cap.concepts {
            None => {
                errors.push(format!(
                    "{where_}: declares no `concepts:` (`concepts: {{}}` for none)"
                ));
                continue;
            }
            Some(d) if d.len() == 1 && d[0].0.is_empty() => {
                errors.push(format!(
                    "{where_}: `concepts` must be a mapping of Concept names"
                ));
                continue;
            }
            Some(d) => d,
        };
        let mut claimed = BTreeSet::new();
        for (name, node) in declared {
            let at = format!("{where_}: concept `{name}`");
            let Some(c) = entries(Some(node)) else {
                errors.push(format!("{at}: must be a mapping"));
                continue;
            };
            if !is_pascal(name) {
                errors.push(format!("{at}: a Concept's name is PascalCase"));
            }
            if let Some((key, _)) = c.iter().find(|(k, _)| !CONCEPT_KEYS.contains(&k.as_str())) {
                errors.push(format!("{at}: `{key}` is not supported"));
            }
            let aggregate = matches!(
                get(&c, "aggregate"),
                Some(YamlOwned::Value(ScalarOwned::Boolean(true)))
            );
            let topic_name = get(&c, "topic").and_then(str_of);
            let topic = topic_name
                .as_ref()
                .and_then(|t| cap.topics.iter().find(|x| x.published.name == t));
            match (&topic_name, topic) {
                (Some(t), None) => errors.push(format!(
                    "{at}: topic `{t}` is no Topic its Capability's registered Modules publish"
                )),
                (_, Some(t)) => {
                    claimed.insert(t.published.name);
                }
                _ => {}
            }
            if aggregate && topic_name.is_none() {
                errors.push(format!(
                    "{at}: an aggregate has a Topic (ADR 0012): name it in `topic:`"
                ));
            }
            let named_module = get(&c, "module").and_then(str_of);
            let module = topic.map(|t| t.module.clone()).or(named_module.clone());
            match &module {
                None => errors.push(format!(
                    "{at}: names neither a `topic:` nor the `module:` that owns it"
                )),
                Some(m) if !cap.modules.contains(m) => errors.push(format!(
                    "{at}: module `{m}` is no registered Module of the `{cap_id}` Capability"
                )),
                _ => {}
            }
            if let (Some(t), Some(m)) = (topic, &named_module)
                && &t.module != m
            {
                errors.push(format!(
                    "{at}: `module: {m}` but its Topic is published by `{}`",
                    t.module
                ));
            }
            let term = get(&c, "glossary").and_then(str_of).unwrap_or(name.clone());
            let definition = terms.get(&term);
            if definition.is_none() {
                errors.push(format!(
                    "{at}: glossary term `{term}` is in neither GLOSSARY.md nor docs/platform/glossary.md"
                ));
            }
            let stem = topic.map(|t| {
                t.published
                    .name
                    .rsplit_once('.')
                    .map_or(t.published.name, |(s, _)| s)
            });
            let cited: Vec<_> = adrs
                .iter()
                .filter(|(_, text)| {
                    stem.is_some_and(|s| text.contains(s))
                        || text.contains(&format!("`{name}`"))
                        || text.contains(&format!("**{term}**"))
                })
                .map(|(n, _)| n.clone())
                .collect();
            let id = format!("{cap_id}/{name}");
            let description = get(&c, "description")
                .and_then(str_of)
                .or(definition.map(|d| d.0.clone()))
                .unwrap_or_default();
            concepts.insert(
                id.clone(),
                json!({
                    "id": id,
                    "name": name,
                    "capability": cap_id,
                    "module": module,
                    "aggregate": aggregate,
                    "description": description,
                    "glossary": { "term": term, "source": definition.map(|d| d.1.clone()) },
                    "topic": topic.map(|t| json!({
                        "name": t.published.name,
                        "entity": t.entity,
                        "eventTypes": t.published.types,
                    })),
                    "operations": ops.iter().filter(|o| carries(o, name)).map(|o| o.id.clone()).collect::<BTreeSet<_>>(),
                    "adrs": cited,
                    "relations": [],
                    "inverses": [],
                }),
            );
            let relations = match entries(get(&c, "relations")) {
                Some(r) => r,
                None => {
                    errors.push(format!("{at}: `relations` must be a mapping"));
                    Vec::new()
                }
            };
            pending.insert(
                id,
                Pending {
                    at,
                    relations,
                    topic: topic.map(|t| (t.fields.clone(), t.entity.clone(), t.path.clone())),
                },
            );
        }
        for topic in &cap.topics {
            if !claimed.contains(topic.published.name) {
                errors.push(format!(
                    "{where_}: Topic `{}` ({}) is no Concept's: declare one with `topic: {}`",
                    topic.published.name, topic.path, topic.published.name
                ));
            }
        }
    }

    for (id, p) in pending {
        let capability = concepts[&id]["capability"].as_str().unwrap().to_owned();
        let module = concepts[&id]["module"].as_str().map(str::to_owned);
        for (name, node) in p.relations {
            let at = format!("{}, relation `{name}`", p.at);
            let Some(r) = entries(Some(&node)) else {
                errors.push(format!("{at}: must be a mapping"));
                continue;
            };
            if !is_snake(&name) {
                errors.push(format!("{at}: a relation's name is snake_case"));
            }
            if let Some((key, _)) = r.iter().find(|(k, _)| !RELATION_KEYS.contains(&k.as_str())) {
                errors.push(format!("{at}: `{key}` is not supported"));
            }
            let field = |key| get(&r, key).and_then(str_of);
            let (Some(to), Some(via), Some(cardinality), Some(inverse)) = (
                field("to"),
                field("via"),
                field("cardinality"),
                field("inverse"),
            ) else {
                let missing = RELATION_KEYS.iter().find(|k| field(k).is_none()).unwrap();
                errors.push(format!("{at}: `{missing}` is required"));
                continue;
            };
            let target = if to.contains('/') {
                to.clone()
            } else {
                format!("{capability}/{to}")
            };
            if !concepts.contains_key(&target) {
                errors.push(format!(
                    "{at}: `{to}` is no Concept of a registered Capability"
                ));
                continue;
            }
            if !CARDINALITIES.contains(&cardinality.as_str()) {
                errors.push(format!(
                    "{at}: cardinality is one of {} (many-to-many is a Concept of its own)",
                    CARDINALITIES.join(", ")
                ));
            }
            if !is_snake(&inverse) {
                errors.push(format!("{at}: `inverse` is snake_case"));
            }
            let mut optional = false;
            match &p.topic {
                None => errors.push(format!(
                    "{at}: `via` names a field of the Concept's Published Record, and it has no `topic:`"
                )),
                Some((fields, entity, path)) => match fields.get(&via).map(String::as_str) {
                    None => errors.push(format!("{at}: `{via}` is no field of `{entity}` ({path})")),
                    Some("Uuid") => {}
                    Some("Option<Uuid>") => optional = true,
                    Some(kind) => errors.push(format!("{at}: `{via}` is `{kind}`, not `Uuid` or `Option<Uuid>`")),
                },
            }
            let owner = concepts[&target]["module"].as_str().map(str::to_owned);
            if let (Some(owner), Some(module)) = (&owner, &module)
                && owner != module
                && !cores
                    .get(module)
                    .is_some_and(|dir| api_dependencies(dir).contains(owner))
            {
                errors.push(format!(
                    "{at}: `{module}` doesn't depend on `{owner}-api`, so it can't hold `{owner}`'s ids"
                ));
            }
            push(
                &mut concepts,
                &id,
                "relations",
                json!({
                    "name": name, "to": target, "via": via, "cardinality": cardinality,
                    "optional": optional, "inverse": inverse,
                }),
            );
            push(
                &mut concepts,
                &target,
                "inverses",
                json!({
                    "name": inverse, "from": id, "relation": name, "cardinality": cardinality,
                }),
            );
        }
    }

    json!({
        "$schema": "./domain-graph.schema.json",
        "about": "The Domain Graph (ADR 0056): generated by `make graph` from each Capability's capability.yaml; never edit it by hand.",
        "capabilities": capabilities.iter().map(|(id, cap)| json!({
            "id": id,
            "label": cap.label,
            "modules": cap.modules.iter().collect::<BTreeSet<_>>(),
            "concepts": concepts.values().filter(|c| c["capability"] == **id).map(|c| c["id"].clone()).collect::<Vec<_>>(),
        })).collect::<Vec<_>>(),
        "concepts": concepts.into_values().collect::<Vec<_>>(),
    })
}

fn push(concepts: &mut BTreeMap<String, Value>, id: &str, key: &str, item: Value) {
    let list = concepts.get_mut(id).unwrap()[key].as_array_mut().unwrap();
    list.push(item);
    list.sort_by_key(|v| v.to_string());
}

fn schema() -> Value {
    let concept_id = json!({ "type": "string", "pattern": "^[a-z][a-z0-9-]*/[A-Z][A-Za-z0-9]*$" });
    json!({
        "$schema": "https://json-schema.org/draft/2020-12/schema",
        "$id": "domain-graph.schema.json",
        "title": "Domain Graph",
        "description": "Each registered Capability's Concepts and the Relations between them (ADR 0056).",
        "type": "object",
        "required": ["capabilities", "concepts"],
        "properties": {
            "$schema": { "type": "string" },
            "about": { "type": "string" },
            "capabilities": { "type": "array", "items": {
                "type": "object",
                "required": ["id", "label", "modules", "concepts"],
                "properties": {
                    "id": { "type": "string" },
                    "label": { "type": "string" },
                    "modules": { "type": "array", "items": { "type": "string" } },
                    "concepts": { "type": "array", "items": concept_id },
                },
            } },
            "concepts": { "type": "array", "items": {
                "type": "object",
                "required": ["id", "name", "capability", "module", "aggregate", "glossary", "topic", "operations", "relations", "inverses"],
                "properties": {
                    "id": concept_id,
                    "name": { "type": "string" },
                    "capability": { "type": "string" },
                    "module": { "type": "string", "description": "The Module that owns it." },
                    "aggregate": { "type": "boolean", "description": "An Aggregate Root with a Topic." },
                    "description": { "type": "string" },
                    "glossary": { "type": "object", "properties": {
                        "term": { "type": "string" }, "source": { "type": ["string", "null"] },
                    } },
                    "topic": { "type": ["object", "null"], "properties": {
                        "name": { "type": "string" },
                        "entity": { "type": "string", "description": "Its Published Record's type." },
                        "eventTypes": { "type": "array", "items": { "type": "string" } },
                    } },
                    "operations": { "type": "array", "items": { "type": "string" },
                        "description": "Operation ids (MCP tool names) whose request or response carries it." },
                    "adrs": { "type": "array", "items": { "type": "string" } },
                    "relations": { "type": "array", "items": {
                        "type": "object",
                        "required": ["name", "to", "via", "cardinality", "inverse"],
                        "properties": {
                            "name": { "type": "string" },
                            "to": concept_id,
                            "via": { "type": "string", "description": "The Published Record's field holding the target's id." },
                            "cardinality": { "enum": CARDINALITIES },
                            "optional": { "type": "boolean" },
                            "inverse": { "type": "string" },
                        },
                    } },
                    "inverses": { "type": "array",
                        "description": "Relations other Concepts declare to this one, read from its side.",
                        "items": {
                            "type": "object",
                            "required": ["name", "from", "relation", "cardinality"],
                            "properties": {
                                "name": { "type": "string" },
                                "from": concept_id,
                                "relation": { "type": "string" },
                                "cardinality": { "enum": CARDINALITIES },
                            },
                        } },
                },
            } },
        },
    })
}

fn mermaid_id(id: &str) -> String {
    id.chars()
        .map(|c| if c.is_ascii_alphanumeric() { c } else { '_' })
        .collect()
}

fn markdown(graph: &Value) -> String {
    let s = |v: &Value| v.as_str().unwrap_or_default().to_owned();
    let mut out = vec![
        "# Domain Graph".to_owned(),
        String::new(),
        "Generated by `make graph` from each Capability's `capability.yaml` (ADR 0056); never edit it by hand. The machine-readable graph is [`domain-graph.json`](domain-graph.json), also served by `describe_domain`.".to_owned(),
        String::new(),
        "```mermaid".to_owned(),
        "flowchart LR".to_owned(),
    ];
    for cap in graph["capabilities"].as_array().unwrap() {
        out.push(format!(
            "  subgraph {}[\"{}\"]",
            mermaid_id(&s(&cap["id"])),
            s(&cap["label"])
        ));
        for id in cap["concepts"].as_array().unwrap() {
            let id = s(id);
            out.push(format!(
                "    {}[\"{}\"]",
                mermaid_id(&id),
                id.rsplit('/').next().unwrap()
            ));
        }
        out.push("  end".to_owned());
    }
    let concepts = graph["concepts"].as_array().unwrap();
    for c in concepts {
        for r in c["relations"].as_array().unwrap() {
            out.push(format!(
                "  {} -->|\"{} / {}\"| {}",
                mermaid_id(&s(&c["id"])),
                s(&r["name"]),
                s(&r["inverse"]),
                mermaid_id(&s(&r["to"]))
            ));
        }
    }
    out.push("```".to_owned());
    out.push(String::new());
    let codes = |v: &Value| {
        v.as_array()
            .unwrap()
            .iter()
            .map(|x| format!("`{}`", s(x)))
            .collect::<Vec<_>>()
            .join(", ")
    };
    for c in concepts {
        out.push(format!("## {}", s(&c["id"])));
        out.push(String::new());
        if !s(&c["description"]).is_empty() {
            out.push(s(&c["description"]));
            out.push(String::new());
        }
        let kind = if c["aggregate"] == true {
            "Aggregate Root"
        } else {
            "Concept"
        };
        out.push(format!("- {kind}, owned by `{}`", s(&c["module"])));
        if c["topic"].is_object() {
            out.push(format!(
                "- Topic `{}` ({})",
                s(&c["topic"]["name"]),
                codes(&c["topic"]["eventTypes"])
            ));
        }
        if !c["operations"].as_array().unwrap().is_empty() {
            out.push(format!("- Operations: {}", codes(&c["operations"])));
        }
        for r in c["relations"].as_array().unwrap() {
            out.push(format!(
                "- `{}` → {} via `{}` ({})",
                s(&r["name"]),
                s(&r["to"]),
                s(&r["via"]),
                s(&r["cardinality"])
            ));
        }
        for r in c["inverses"].as_array().unwrap() {
            out.push(format!(
                "- `{}` ← {} (its `{}`)",
                s(&r["name"]),
                s(&r["from"]),
                s(&r["relation"])
            ));
        }
        if !c["adrs"].as_array().unwrap().is_empty() {
            let adrs: Vec<_> = c["adrs"].as_array().unwrap().iter().map(s).collect();
            out.push(format!("- ADRs: {}", adrs.join(", ")));
        }
        out.push(String::new());
    }
    out.join("\n")
}

fn main() {
    let check = std::env::args().nth(1).as_deref() == Some("--check");
    let mut errors = Vec::new();
    let graph = build(&mut errors);
    if !errors.is_empty() {
        eprintln!("{}", errors.join("\n"));
        std::process::exit(1);
    }
    let docs = root().join("docs");
    let files = [
        (
            docs.join("domain-graph.json"),
            serde_json::to_string_pretty(&graph).unwrap() + "\n",
        ),
        (
            docs.join("domain-graph.schema.json"),
            serde_json::to_string_pretty(&schema()).unwrap() + "\n",
        ),
        (docs.join("domain-graph.md"), markdown(&graph)),
    ];
    if check {
        let stale: Vec<_> = files
            .iter()
            .filter(|(path, text)| fs::read_to_string(path).ok().as_ref() != Some(text))
            .map(|(path, _)| format!("docs/{}", path.file_name().unwrap().to_string_lossy()))
            .collect();
        if !stale.is_empty() {
            eprintln!(
                "{}: stale: run 'make graph' and commit it",
                stale.join(", ")
            );
            std::process::exit(1);
        }
        return;
    }
    for (path, text) in &files {
        fs::write(path, text).expect("write the Domain Graph");
    }
    println!("wrote docs/domain-graph.json, docs/domain-graph.schema.json, docs/domain-graph.md");
}

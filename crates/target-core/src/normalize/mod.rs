//! Normalization: catalog entities in, the canonical content and the raw entities out
//! (spec `canonical-graph-model`, `docs/explanation/decisions/0016-relation-mapping-extensions.md`).
//!
//! The input is untrusted. Each entity is a decoded JSON value of any shape; one that cannot
//! be read becomes an `undecodable-entity` finding and never stops the others. Edges are read
//! from the `relations` array, as the catalog API returns it
//! (`docs/explanation/studies/relation-semantics.md`); `spec` is read only to tell which entity declared
//! a relation. The result does not depend on the order of the entities or of their relations.
//!
//! `spec.definition` is removed from every stored entity. Each API node gets one definition
//! record in its place, built by [`crate::apidef`]: an API without a definition has a record
//! too, with the status `missing`.
//!
//! What each finding holds:
//!
//! | Kind | Subject | Detail |
//! |---|---|---|
//! | `dangling` | the entity carrying the relation | `<type> <missing ref>: ` and the note |
//! | `unknown-relation` | the entity carrying the relation | `<type> <target>` |
//! | `self-relation` | the entity | the relation type, the forward name of its pair |
//! | `dependsOn-api` | the depending entity | the edge id |
//! | `dependsOn-non-dependency-target` | the depending entity | `<target>: kind <kind>` |
//! | `relation-target-kind-mismatch` | the consumer or provider | `<consumesApi or providesApi> <target>: kind <kind>` |
//! | `multi-provider-api` | the API | `declared providers: <refs>` |
//! | `self-consumption` | the component | `<api>, <sole provider or one of several providers (n)>; edges: <edge ids>` |
//! | `undecodable-entity` | the ref, or `unknown` | why, never quoting the entity |
//! | `duplicate-entity` | the ref | how many different entities carry it |
//!
//! Kinds are written in lower case everywhere, as they are in a ref.

use std::collections::{BTreeMap, BTreeSet};

use serde_json::{Map, Value};

use crate::apidef;
use crate::model::{
    Content, DECLARED_BY_UNKNOWN, Edge, EdgeClass, Finding, Node, SCHEMA_VERSION, SOURCE_BACKSTAGE,
    edge_id,
};

mod refs;

pub use refs::{DEFAULT_NAMESPACE, entity_ref, normalized_ref};
use refs::{kind_of, parse_ref, valid_part};

/// The kinds of finding the normalization records.
pub mod finding {
    /// A relation whose target is not an entity of the catalog.
    pub const DANGLING: &str = "dangling";
    /// A relation type outside the five pairs and the organisation relations.
    pub const UNKNOWN_RELATION: &str = "unknown-relation";
    /// An entity that could not be read.
    pub const UNDECODABLE_ENTITY: &str = "undecodable-entity";
    /// Several different entities carry one ref; one is kept.
    pub const DUPLICATE_ENTITY: &str = "duplicate-entity";
    /// A relation from an entity to itself.
    pub const SELF_RELATION: &str = "self-relation";
    /// A component requires an API it provides.
    pub const SELF_CONSUMPTION: &str = "self-consumption";
    /// An API declared with several providers.
    pub const MULTI_PROVIDER_API: &str = "multi-provider-api";
    /// A `dependsOn` whose target is an API.
    pub const DEPENDS_ON_API: &str = "dependsOn-api";
    /// A `dependsOn` whose target is not a Component, a Resource or an API.
    pub const DEPENDS_ON_NON_DEPENDENCY_TARGET: &str = "dependsOn-non-dependency-target";
    /// A `consumesApi` or `providesApi` whose API side is not an API.
    pub const RELATION_TARGET_KIND_MISMATCH: &str = "relation-target-kind-mismatch";

    /// The note every `dangling` finding ends with.
    pub const DANGLING_NOTE: &str =
        "no such entity in the catalog; the target may have failed catalog processing";
    /// How a `self-consumption` finding words the only declared provider of an API.
    pub const SOLE_PROVIDER: &str = "sole provider";
    /// How a `self-consumption` finding words one of several declared providers; the count
    /// follows in parentheses.
    pub const SEVERAL_PROVIDERS: &str = "one of several providers";
    /// The detail of an `undecodable-entity` finding for an entity its reader could not
    /// decode at all.
    pub const NOT_DECODED: &str = "the entity could not be decoded";
    /// The subject of an `undecodable-entity` finding whose ref cannot be read.
    pub const SUBJECT_UNKNOWN: &str = "unknown";
}

/// The kinds that always become nodes, in lower case.
pub const INGESTED_KINDS: [&str; 6] = ["api", "component", "domain", "group", "resource", "system"];

/// The organisation relation types: recognized, never stored as edges and never reported
/// as unknown (`docs/explanation/decisions/0016-relation-mapping-extensions.md`).
pub const ORGANISATION_RELATIONS: [&str; 4] = ["childOf", "hasMember", "memberOf", "parentOf"];

/// The kind whose entities carry a definition record.
const API_KIND: &str = "api";

/// The kind that becomes a node only when it is referenced as an owner.
pub const OWNER_ONLY_KIND: &str = "user";

/// What normalization gives: the hashed content, in canonical form, and the raw entities.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Normalized {
    /// The canonical model. Already in the canonical form of [`Content::into_canonical`].
    pub content: Content,
    /// The original entity of each node, minus `spec.definition`, by node id.
    pub raw: BTreeMap<String, Value>,
}

/// One of the five relation pairs of brief §3.2.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Pair {
    DependsOn,
    ConsumesApi,
    ProvidesApi,
    PartOf,
    OwnedBy,
}

impl Pair {
    /// The name of the forward relation of the pair.
    const fn forward(self) -> &'static str {
        match self {
            Self::DependsOn => "dependsOn",
            Self::ConsumesApi => "consumesApi",
            Self::ProvidesApi => "providesApi",
            Self::PartOf => "partOf",
            Self::OwnedBy => "ownedBy",
        }
    }
}

/// What a relation type is to the mapping.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum RelationType {
    /// One side of a pair. `forward` is false for the inverse name.
    Paired { pair: Pair, forward: bool },
    /// `memberOf`, `hasMember`, `childOf`, `parentOf`: recognized, never stored.
    Organisation,
    /// Anything else.
    Unknown,
}

impl RelationType {
    fn of(name: &str) -> Self {
        let (pair, forward) = match name {
            "dependsOn" => (Pair::DependsOn, true),
            "dependencyOf" => (Pair::DependsOn, false),
            "consumesApi" => (Pair::ConsumesApi, true),
            "apiConsumedBy" => (Pair::ConsumesApi, false),
            "providesApi" => (Pair::ProvidesApi, true),
            "apiProvidedBy" => (Pair::ProvidesApi, false),
            "partOf" => (Pair::PartOf, true),
            "hasPart" => (Pair::PartOf, false),
            "ownedBy" => (Pair::OwnedBy, true),
            "ownerOf" => (Pair::OwnedBy, false),
            name if ORGANISATION_RELATIONS.contains(&name) => return Self::Organisation,
            _ => return Self::Unknown,
        };
        Self::Paired { pair, forward }
    }
}

/// An entity that could be read.
struct Decoded<'a> {
    id: String,
    kind: String,
    namespace: String,
    name: &'a str,
    value: &'a Value,
    metadata: &'a Map<String, Value>,
    spec: Option<&'a Map<String, Value>>,
    /// Relation type and target ref, the ref normalized.
    relations: Vec<(&'a str, String)>,
}

/// Why an entity could not be read, with its ref when that much is readable.
struct Undecodable {
    entity_ref: Option<String>,
    reason: &'static str,
}

fn decode(value: &Value) -> Result<Decoded<'_>, Undecodable> {
    let entity_ref = entity_ref(value);
    let fail = |reason| Undecodable {
        entity_ref: entity_ref.clone(),
        reason,
    };
    let object = value
        .as_object()
        .ok_or_else(|| fail("the entity is not an object"))?;
    let id = entity_ref
        .clone()
        .ok_or_else(|| fail("kind, metadata.name or metadata.namespace is missing or malformed"))?;
    let metadata = object
        .get("metadata")
        .and_then(Value::as_object)
        .ok_or_else(|| fail("metadata is not an object"))?;
    let name = metadata
        .get("name")
        .and_then(Value::as_str)
        .ok_or_else(|| fail("metadata.name is not a string"))?;
    let spec = match object.get("spec") {
        None | Some(Value::Null) => None,
        Some(Value::Object(spec)) => Some(spec),
        Some(_) => return Err(fail("spec is not an object")),
    };
    let listed = match object.get("relations") {
        None | Some(Value::Null) => &[][..],
        Some(Value::Array(listed)) => listed.as_slice(),
        Some(_) => return Err(fail("relations is not a list")),
    };
    let (kind, rest) = id.split_once(':').unwrap_or((id.as_str(), ""));
    let namespace = rest.split_once('/').map_or("", |(namespace, _)| namespace);
    let mut relations = Vec::with_capacity(listed.len());
    for relation in listed {
        let relation_type = relation
            .get("type")
            .and_then(Value::as_str)
            .filter(|relation_type| valid_part(relation_type))
            .ok_or_else(|| fail("a relation has no usable type"))?;
        let target = relation
            .get("targetRef")
            .and_then(Value::as_str)
            .and_then(|target| parse_ref(target, None, DEFAULT_NAMESPACE))
            .ok_or_else(|| fail("a relation has no usable targetRef"))?;
        relations.push((relation_type, target));
    }
    Ok(Decoded {
        kind: kind.to_owned(),
        namespace: namespace.to_owned(),
        id,
        name,
        value,
        metadata,
        spec,
        relations,
    })
}

/// The relations read from every node entity, each pair collapsed, with the findings they
/// give.
#[derive(Default)]
struct Facts {
    /// Source, class and target of each edge, with the relation names that produced it.
    edges: BTreeMap<(String, EdgeClass, String), BTreeSet<String>>,
    /// The declared owners of each entity, existing or not.
    owners: BTreeMap<String, BTreeSet<String>>,
    /// The declared parents of each entity, existing or not.
    parents: BTreeMap<String, BTreeSet<String>>,
    findings: BTreeSet<Finding>,
}

impl Facts {
    fn find(&mut self, kind: &str, subject: &str, detail: String) {
        self.findings.insert(Finding {
            kind: kind.to_owned(),
            subject: subject.to_owned(),
            detail,
        });
    }

    fn edge(&mut self, source: &str, class: EdgeClass, target: &str, declared: &str) {
        self.edges
            .entry((source.to_owned(), class, target.to_owned()))
            .or_default()
            .insert(declared.to_owned());
    }
}

/// Turns catalog entities into the canonical content.
///
/// `entities` are the entities as the catalog returns them, of any kind and in any order:
/// the kinds of [`INGESTED_KINDS`] become nodes, a User does when it is referenced as an
/// owner, and every other kind is counted only. `existing_refs` are the refs of all the
/// entities the catalog holds, of every kind (pass 2 of the ingest): they tell a relation to
/// an entity that is not ingested from a dangling one. The refs of `entities` themselves
/// count as existing whether or not they are listed there.
#[must_use]
pub fn normalize(entities: &[Value], existing_refs: &BTreeSet<String>) -> Normalized {
    normalize_with_undecoded(entities, existing_refs, &[])
}

/// As [`normalize`], for a reader that could not decode some entities at all and so has no
/// value to hand over for them: `undecoded` holds one item per such entity, its ref when
/// that much could be read. Each becomes an `undecodable-entity` finding, worded and counted
/// like the ones [`normalize`] records itself, and its ref counts as existing. The order of
/// `undecoded` does not matter.
#[must_use]
pub fn normalize_with_undecoded(
    entities: &[Value],
    existing_refs: &BTreeSet<String>,
    undecoded: &[Option<String>],
) -> Normalized {
    let mut facts = Facts::default();
    let mut known: BTreeSet<String> = existing_refs
        .iter()
        .filter_map(|existing| parse_ref(existing, None, DEFAULT_NAMESPACE))
        .collect();

    let decoded = decode_all(entities, undecoded, &mut known, &mut facts);
    let nodes = select_nodes(decoded);

    for entity in nodes.values() {
        for (relation_type, target) in &entity.relations {
            read_relation(entity, relation_type, target, &known, &nodes, &mut facts);
        }
    }
    find_api_patterns(&mut facts);

    let mut raw = BTreeMap::new();
    let mut definitions = BTreeMap::new();
    for (id, entity) in &nodes {
        let mut stored = entity.value.clone();
        // The definition leaves the entity here. Of an API it leaves a record: hash, size,
        // format, status, reason and operations. Its text is stored nowhere.
        let definition = take_definition(&mut stored);
        if entity.kind == API_KIND {
            let declared_type = entity
                .spec
                .and_then(|spec| spec.get("type"))
                .and_then(Value::as_str);
            definitions.insert(
                id.clone(),
                apidef::record(definition.as_ref(), declared_type),
            );
        }
        raw.insert(id.clone(), stored);
    }

    let mut kind_counts: BTreeMap<String, u64> = BTreeMap::new();
    for existing in &known {
        *kind_counts.entry(kind_of(existing).to_owned()).or_default() += 1;
    }

    let mut edges: Vec<Edge> = facts
        .edges
        .iter()
        .map(|((source, class, target), declared)| {
            Edge::new(
                source.as_str(),
                *class,
                target.as_str(),
                declared.iter().cloned().collect(),
                declared_by(source, *class, target, &nodes),
                SOURCE_BACKSTAGE,
            )
        })
        .collect();
    edges.sort_unstable_by(|a, b| a.id.cmp(&b.id));

    let content = Content {
        schema_version: SCHEMA_VERSION,
        nodes: nodes
            .values()
            .map(|entity| build_node(entity, &facts))
            .collect(),
        edges,
        definitions,
        findings: facts.findings.into_iter().collect(),
        kind_counts,
    };
    Normalized { content, raw }
}

/// Decodes every entity, records the ones that cannot be read, and keeps one entity per ref.
fn decode_all<'a>(
    entities: &'a [Value],
    undecoded: &[Option<String>],
    known: &mut BTreeSet<String>,
    facts: &mut Facts,
) -> BTreeMap<String, Decoded<'a>> {
    let mut by_ref: BTreeMap<String, Vec<Decoded<'a>>> = BTreeMap::new();
    let mut unreadable: BTreeMap<&'static str, u64> = BTreeMap::new();
    let mut record = |undecodable: Undecodable, known: &mut BTreeSet<String>| {
        // A ref that is not one is no subject: the entity is counted with the unreadable.
        let entity_ref = undecodable
            .entity_ref
            .and_then(|written| parse_ref(&written, None, DEFAULT_NAMESPACE));
        match entity_ref {
            Some(entity_ref) => {
                facts.find(
                    finding::UNDECODABLE_ENTITY,
                    &entity_ref,
                    undecodable.reason.to_owned(),
                );
                known.insert(entity_ref);
            }
            None => *unreadable.entry(undecodable.reason).or_default() += 1,
        }
    };
    for value in entities {
        match decode(value) {
            Ok(entity) => {
                known.insert(entity.id.clone());
                by_ref.entry(entity.id.clone()).or_default().push(entity);
            }
            Err(undecodable) => record(undecodable, known),
        }
    }
    for entity_ref in undecoded {
        record(
            Undecodable {
                entity_ref: entity_ref.clone(),
                reason: finding::NOT_DECODED,
            },
            known,
        );
    }
    // Entities without a readable ref cannot be told apart, and findings are a set: they
    // are counted per reason.
    for (reason, count) in unreadable {
        facts.find(
            finding::UNDECODABLE_ENTITY,
            finding::SUBJECT_UNKNOWN,
            format!("{reason} ({count} without a readable ref)"),
        );
    }

    let mut decoded = BTreeMap::new();
    for (id, mut candidates) in by_ref {
        // The same entity seen twice is one entity. Different entities under one ref: the
        // one whose JSON text sorts first is kept, whatever the input order.
        candidates.sort_by_cached_key(|candidate| candidate.value.to_string());
        candidates.dedup_by(|a, b| a.value == b.value);
        if candidates.len() > 1 {
            facts.find(
                finding::DUPLICATE_ENTITY,
                &id,
                format!(
                    "{} different entities carry this ref; one is kept",
                    candidates.len()
                ),
            );
        }
        if let Some(kept) = candidates.into_iter().next() {
            decoded.insert(id, kept);
        }
    }
    decoded
}

/// The entities that become nodes: the ingested kinds, and the users referenced as owners.
fn select_nodes(mut decoded: BTreeMap<String, Decoded<'_>>) -> BTreeMap<String, Decoded<'_>> {
    let always = |id: &str| INGESTED_KINDS.contains(&kind_of(id));
    let mut owners: BTreeSet<String> = BTreeSet::new();
    for entity in decoded.values() {
        for (relation_type, target) in &entity.relations {
            if always(&entity.id) && *relation_type == "ownedBy" {
                owners.insert(target.clone());
            } else if *relation_type == "ownerOf" && always(target) && decoded.contains_key(target)
            {
                owners.insert(entity.id.clone());
            }
        }
    }
    decoded
        .retain(|id, entity| always(id) || (entity.kind == OWNER_ONLY_KIND && owners.contains(id)));
    decoded
}

/// Reads one relation of a node entity into edges, attributes and findings.
fn read_relation(
    carrier: &Decoded<'_>,
    relation_type: &str,
    target: &str,
    known: &BTreeSet<String>,
    nodes: &BTreeMap<String, Decoded<'_>>,
    facts: &mut Facts,
) {
    let mapped = RelationType::of(relation_type);
    let is_node = |id: &str| nodes.contains_key(id);
    // The requiring, consuming, providing, contained or owned entity first.
    let (from, to) = match mapped {
        RelationType::Paired { forward: false, .. } => (target, carrier.id.as_str()),
        _ => (carrier.id.as_str(), target),
    };

    // A declared owner or parent is an attribute of the node whether or not it exists.
    match mapped {
        RelationType::Paired {
            pair: Pair::OwnedBy,
            ..
        } => {
            facts
                .owners
                .entry(from.to_owned())
                .or_default()
                .insert(to.to_owned());
        }
        RelationType::Paired {
            pair: Pair::PartOf, ..
        } => {
            facts
                .parents
                .entry(from.to_owned())
                .or_default()
                .insert(to.to_owned());
        }
        _ => {}
    }

    if !known.contains(target) {
        facts.find(
            finding::DANGLING,
            &carrier.id,
            format!("{relation_type} {target}: {}", finding::DANGLING_NOTE),
        );
        return;
    }
    let pair = match mapped {
        RelationType::Organisation => return,
        RelationType::Unknown => {
            if carrier.id == target {
                facts.find(
                    finding::SELF_RELATION,
                    &carrier.id,
                    relation_type.to_owned(),
                );
            }
            facts.find(
                finding::UNKNOWN_RELATION,
                &carrier.id,
                format!("{relation_type} {target}"),
            );
            if is_node(target) {
                facts.edge(&carrier.id, EdgeClass::Unknown, target, relation_type);
            }
            return;
        }
        RelationType::Paired { pair, .. } => pair,
    };
    if from == to {
        facts.find(finding::SELF_RELATION, from, pair.forward().to_owned());
    }

    let both_nodes = is_node(from) && is_node(to);
    match pair {
        Pair::DependsOn => {
            let class = match kind_of(to) {
                "component" | "api" => EdgeClass::Technical,
                "resource" => EdgeClass::Infrastructure,
                kind => {
                    if !is_node(from) {
                        return;
                    }
                    facts.find(
                        finding::DEPENDS_ON_NON_DEPENDENCY_TARGET,
                        from,
                        format!("{to}: kind {kind}"),
                    );
                    return;
                }
            };
            if both_nodes {
                facts.edge(from, class, to, relation_type);
                if kind_of(to) == "api" {
                    facts.find(finding::DEPENDS_ON_API, from, edge_id(from, class, to));
                }
            }
        }
        Pair::ConsumesApi | Pair::ProvidesApi => {
            if kind_of(to) != "api" {
                if !is_node(from) {
                    return;
                }
                facts.find(
                    finding::RELATION_TARGET_KIND_MISMATCH,
                    from,
                    format!("{} {to}: kind {}", pair.forward(), kind_of(to)),
                );
            } else if both_nodes && pair == Pair::ConsumesApi {
                facts.edge(from, EdgeClass::ApiConsumption, to, relation_type);
            } else if both_nodes {
                // Reversed: the API requires its provider.
                facts.edge(to, EdgeClass::ApiProvision, from, relation_type);
            }
        }
        Pair::PartOf => {
            if both_nodes {
                facts.edge(from, EdgeClass::Containment, to, relation_type);
            }
        }
        Pair::OwnedBy => {
            if both_nodes {
                facts.edge(from, EdgeClass::Ownership, to, relation_type);
            }
        }
    }
}

/// The findings that need every edge: APIs with several providers, and components that
/// require an API they provide. Provider sets are read here, before any type filter.
fn find_api_patterns(facts: &mut Facts) {
    let mut providers: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    for (api, class, provider) in facts.edges.keys() {
        if *class == EdgeClass::ApiProvision {
            providers.entry(api).or_default().insert(provider);
        }
    }
    let mut found = Vec::new();
    for (api, providers) in &providers {
        if providers.len() > 1 {
            let listed: Vec<&str> = providers.iter().copied().collect();
            found.push(Finding {
                kind: finding::MULTI_PROVIDER_API.to_owned(),
                subject: (*api).to_owned(),
                detail: format!("declared providers: {}", listed.join(", ")),
            });
        }
        for provider in providers {
            let edges: Vec<String> = [EdgeClass::ApiConsumption, EdgeClass::Technical]
                .into_iter()
                .filter(|class| {
                    facts
                        .edges
                        .contains_key(&((*provider).to_owned(), *class, (*api).to_owned()))
                })
                .map(|class| edge_id(provider, class, api))
                .collect();
            if edges.is_empty() {
                continue;
            }
            let share = if providers.len() == 1 {
                finding::SOLE_PROVIDER.to_owned()
            } else {
                format!("{} ({})", finding::SEVERAL_PROVIDERS, providers.len())
            };
            found.push(Finding {
                kind: finding::SELF_CONSUMPTION.to_owned(),
                subject: (*provider).to_owned(),
                detail: format!("{api}, {share}; edges: {}", edges.join("; ")),
            });
        }
    }
    facts.findings.extend(found);
}

/// The entity that declared an edge, read from `spec`, or [`DECLARED_BY_UNKNOWN`]. When
/// both ends declare a dependency, the requiring one is named.
fn declared_by(
    source: &str,
    class: EdgeClass,
    target: &str,
    nodes: &BTreeMap<String, Decoded<'_>>,
) -> String {
    let declares = |declarer: &str, fields: &[(&str, Option<&str>)], other: &str| {
        nodes.get(declarer).is_some_and(|entity| {
            fields
                .iter()
                .any(|(field, default_kind)| spec_lists(entity, field, *default_kind, other))
        })
    };
    let declarer = match class {
        EdgeClass::Technical | EdgeClass::Infrastructure => {
            if declares(source, &[("dependsOn", None)], target) {
                Some(source)
            } else if declares(target, &[("dependencyOf", None)], source) {
                Some(target)
            } else {
                None
            }
        }
        EdgeClass::ApiConsumption => {
            declares(source, &[("consumesApis", Some("api"))], target).then_some(source)
        }
        // The edge runs from the API to its provider; the provider declares it.
        EdgeClass::ApiProvision => {
            declares(target, &[("providesApis", Some("api"))], source).then_some(target)
        }
        EdgeClass::Containment => declares(
            source,
            &[
                ("system", Some("system")),
                ("domain", Some("domain")),
                ("subcomponentOf", Some("component")),
                ("subdomainOf", Some("domain")),
            ],
            target,
        )
        .then_some(source),
        EdgeClass::Ownership => {
            declares(source, &[("owner", Some("group"))], target).then_some(source)
        }
        EdgeClass::Unknown => None,
    };
    declarer.unwrap_or(DECLARED_BY_UNKNOWN).to_owned()
}

/// Whether `spec.<field>` of the entity, one ref or a list of refs, names `other`. A ref
/// written without a kind takes `default_kind`, one without a namespace takes the namespace
/// of the declaring entity, as the catalog does.
fn spec_lists(entity: &Decoded<'_>, field: &str, default_kind: Option<&str>, other: &str) -> bool {
    let names = |written: &Value| {
        written
            .as_str()
            .and_then(|written| parse_ref(written, default_kind, &entity.namespace))
            .is_some_and(|declared| declared == other)
    };
    match entity.spec.and_then(|spec| spec.get(field)) {
        Some(Value::Array(written)) => written.iter().any(names),
        Some(written) => names(written),
        None => false,
    }
}

fn build_node(entity: &Decoded<'_>, facts: &Facts) -> Node {
    let text = |object: Option<&Map<String, Value>>, field: &str| {
        object
            .and_then(|object| object.get(field))
            .and_then(Value::as_str)
            .map(str::to_owned)
    };
    // The first by ref when several are declared, so the choice never depends on order.
    let parent_of_kind = |child: &str, kind: &str| {
        facts
            .parents
            .get(child)
            .and_then(|parents| parents.iter().find(|parent| kind_of(parent) == kind))
            .cloned()
    };
    let system = parent_of_kind(&entity.id, "system");
    let domain = if entity.kind == "system" {
        parent_of_kind(&entity.id, "domain")
    } else {
        system
            .as_deref()
            .and_then(|system| parent_of_kind(system, "domain"))
    };
    let mut tags: Vec<String> = entity
        .metadata
        .get("tags")
        .and_then(Value::as_array)
        .map(|tags| {
            tags.iter()
                .filter_map(Value::as_str)
                .map(str::to_owned)
                .collect()
        })
        .unwrap_or_default();
    tags.sort_unstable();
    tags.dedup();
    Node {
        id: entity.id.clone(),
        kind: entity.kind.clone(),
        entity_type: text(entity.spec, "type"),
        name: entity.name.to_owned(),
        namespace: entity.namespace.clone(),
        title: text(Some(entity.metadata), "title"),
        owner: facts
            .owners
            .get(&entity.id)
            .and_then(|owners| owners.iter().next())
            .cloned(),
        system,
        domain,
        lifecycle: text(entity.spec, "lifecycle"),
        tags,
        source: SOURCE_BACKSTAGE.to_owned(),
    }
}

/// Removes `spec.definition` from an entity and returns it.
fn take_definition(entity: &mut Value) -> Option<Value> {
    entity
        .get_mut("spec")
        .and_then(Value::as_object_mut)
        .and_then(|spec| spec.remove("definition"))
}

#[cfg(test)]
mod tests;

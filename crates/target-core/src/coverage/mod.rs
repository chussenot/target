//! The coverage report: how completely one snapshot declares its entities and their
//! dependencies (spec `catalog-coverage`, brief §8).
//!
//! [`report`] is a function of the snapshot and of the analysis configuration, and of
//! nothing else. It states what the catalog declares and makes no assessment of it.
//!
//! | Term | Meaning here |
//! |---|---|
//! | dependency edge | a stored edge of class `technical`, `infrastructure`, `api-consumption` or `api-provision` whose source and target differ |
//! | component in scope | a component whose declared type is not an excluded type |
//! | provider of an API | the target of an `api-provision` edge from the API |
//! | consumer of an API | the source of an `api-consumption` or `technical` edge to the API |
//! | owner, system | the attributes of the node, as declared |
//!
//! A stored edge counts whatever a projection will later do with it: a component that
//! consumes the API it alone provides has an outgoing and an incoming dependency edge here.

use std::collections::{BTreeMap, BTreeSet};

use crate::TOOL_VERSION;
use crate::config::AnalysisConfig;
use crate::dto::coverage::{
    Apis, Attributes, Breakdown, Coverage, CoverageReport, Definitions, DependencyEdges, Entities,
    EntityList, EntityRef, ExcludedType, FindingEntry, FindingKind, Group, KindCount, Measure,
    Membership, MultiProviderApi, MultiProviderApis, NamedCount, RelationCount, Relations, Share,
    TypeCount, UnusableDefinition, UnusableDefinitions,
};
use crate::dto::{AnalysisInfo, Envelope, SnapshotInfo};
use crate::model::{Content, DefinitionFormat, Edge, EdgeClass, Node, ParseStatus, Snapshot};
use crate::normalize::{ORGANISATION_RELATIONS, finding};

mod document;

#[cfg(test)]
mod tests;

pub use document::{DEFAULT_LIST_LIMIT, document};

/// The edge classes that are dependency edges.
pub const DEPENDENCY_CLASSES: [EdgeClass; 4] = [
    EdgeClass::Technical,
    EdgeClass::Infrastructure,
    EdgeClass::ApiConsumption,
    EdgeClass::ApiProvision,
];

/// The finding kinds the report always shows, with a count of zero when the snapshot
/// records none. Any other kind a snapshot records follows them, by name.
pub const FINDING_KINDS: [&str; 10] = [
    finding::DANGLING,
    finding::UNKNOWN_RELATION,
    finding::UNDECODABLE_ENTITY,
    finding::DUPLICATE_ENTITY,
    finding::SELF_RELATION,
    finding::SELF_CONSUMPTION,
    finding::MULTI_PROVIDER_API,
    finding::DEPENDS_ON_API,
    finding::DEPENDS_ON_NON_DEPENDENCY_TARGET,
    finding::RELATION_TARGET_KIND_MISMATCH,
];

/// What the report says of every `dangling` finding.
pub const DANGLING_NOTE: &str = "The target of each relation below is not an entity of the catalog. The target may have failed catalog processing.";

/// The status the report gives an API node that has no definition record. Normalization
/// gives every API a record; a canonical graph file may not.
pub const STATUS_NOT_RECORDED: &str = "not-recorded";

/// The parse statuses, in the order of the model.
const STATUSES: [ParseStatus; 8] = [
    ParseStatus::Parsed,
    ParseStatus::Partial,
    ParseStatus::NoOperations,
    ParseStatus::UnresolvedPlaceholder,
    ParseStatus::UnsupportedFormat,
    ParseStatus::Invalid,
    ParseStatus::LimitExceeded,
    ParseStatus::Missing,
];

const COMPONENT: &str = "component";
const API: &str = "api";
const RESOURCE: &str = "resource";
/// The kinds whose entities declare an owner in the catalog model.
const OWNED_KINDS: [&str; 5] = [API, COMPONENT, "domain", RESOURCE, "system"];
/// The kinds whose entities declare a system.
const SYSTEM_KINDS: [&str; 3] = [API, COMPONENT, RESOURCE];

const fn status_name(status: ParseStatus) -> &'static str {
    match status {
        ParseStatus::Parsed => "parsed",
        ParseStatus::Partial => "partial",
        ParseStatus::NoOperations => "no-operations",
        ParseStatus::UnresolvedPlaceholder => "unresolved-placeholder",
        ParseStatus::UnsupportedFormat => "unsupported-format",
        ParseStatus::Invalid => "invalid",
        ParseStatus::LimitExceeded => "limit-exceeded",
        ParseStatus::Missing => "missing",
    }
}

const fn format_name(format: DefinitionFormat) -> &'static str {
    match format {
        DefinitionFormat::Openapi => "openapi",
        DefinitionFormat::Asyncapi => "asyncapi",
        DefinitionFormat::Grpc => "grpc",
        DefinitionFormat::Graphql => "graphql",
        DefinitionFormat::Unknown => "unknown",
    }
}

fn count(len: usize) -> u64 {
    u64::try_from(len).unwrap_or(u64::MAX)
}

fn entity(node: &Node) -> EntityRef {
    EntityRef {
        entity_ref: node.id.clone(),
        title: node.title.clone(),
    }
}

fn entity_list(nodes: &[&Node]) -> EntityList {
    EntityList {
        count: count(nodes.len()),
        entities: nodes.iter().map(|node| entity(node)).collect(),
    }
}

fn share(nodes: &[&Node], of: usize) -> Share {
    Share {
        count: count(nodes.len()),
        of: count(of),
        applicable: of > 0,
        entities: nodes.iter().map(|node| entity(node)).collect(),
    }
}

/// The nodes of `from` whose id `keep` accepts, in the same order.
fn select<'n>(from: &[&'n Node], keep: impl Fn(&str) -> bool) -> Vec<&'n Node> {
    from.iter()
        .copied()
        .filter(|node| keep(node.id.as_str()))
        .collect()
}

/// The owner or the system a count goes to.
#[derive(Debug, Clone, PartialEq, Eq, PartialOrd, Ord)]
enum GroupKey {
    Declared(String),
    NoneDeclared,
    OutsideSnapshot,
}

impl GroupKey {
    fn of(node: Option<&&Node>, attribute: impl Fn(&Node) -> Option<&String>) -> Self {
        match node {
            None => Self::OutsideSnapshot,
            Some(node) => attribute(node).map_or(Self::NoneDeclared, |declared| {
                Self::Declared(declared.clone())
            }),
        }
    }

    fn group(self, counts: BTreeMap<String, u64>) -> Group {
        let (membership, group_ref) = match self {
            Self::Declared(declared) => (Membership::Declared, Some(declared)),
            Self::NoneDeclared => (Membership::NoneDeclared, None),
            Self::OutsideSnapshot => (Membership::OutsideSnapshot, None),
        };
        Group {
            membership,
            group_ref,
            counts,
        }
    }
}

/// Collects the measures and attributes each count to an owner and to a system.
struct Tally<'a> {
    nodes: &'a BTreeMap<&'a str, &'a Node>,
    measures: Vec<Measure>,
    by_owner: BTreeMap<GroupKey, BTreeMap<String, u64>>,
    by_system: BTreeMap<GroupKey, BTreeMap<String, u64>>,
}

impl<'a> Tally<'a> {
    fn new(nodes: &'a BTreeMap<&'a str, &'a Node>) -> Self {
        Self {
            nodes,
            measures: Vec::new(),
            by_owner: BTreeMap::new(),
            by_system: BTreeMap::new(),
        }
    }

    /// Records one measure. Each subject is one unit of the count, attributed to the owner
    /// and to the system of the node it names.
    fn add<'s>(
        &mut self,
        id: impl Into<String>,
        label: &str,
        qualifier: Option<&str>,
        share_of: Option<&str>,
        subjects: impl IntoIterator<Item = &'s str>,
    ) {
        let id = id.into();
        let mut overall = 0u64;
        for subject in subjects {
            overall += 1;
            let node = self.nodes.get(subject);
            let owner = GroupKey::of(node, |node| node.owner.as_ref());
            let system = GroupKey::of(node, |node| node.system.as_ref());
            *self
                .by_owner
                .entry(owner)
                .or_default()
                .entry(id.clone())
                .or_default() += 1;
            *self
                .by_system
                .entry(system)
                .or_default()
                .entry(id.clone())
                .or_default() += 1;
        }
        self.measures.push(Measure {
            id,
            label: label.to_owned(),
            qualifier: qualifier.map(str::to_owned),
            overall,
            share_of: share_of.map(str::to_owned),
        });
    }

    fn nodes<'s>(nodes: &'s [&'s Node]) -> impl Iterator<Item = &'s str> {
        nodes.iter().map(|node| node.id.as_str())
    }

    fn finish(self) -> Breakdown {
        let groups = |groups: BTreeMap<GroupKey, BTreeMap<String, u64>>| {
            groups
                .into_iter()
                .map(|(key, counts)| key.group(counts))
                .collect()
        };
        Breakdown {
            measures: self.measures,
            by_owner: groups(self.by_owner),
            by_system: groups(self.by_system),
        }
    }
}

/// The coverage report of `snapshot` under `config`.
///
/// The same snapshot, tool version and configuration give the same report, and the report
/// serializes to the same bytes.
///
/// Coverage reads no label. Its envelope states the thresholds and the platform entities
/// all the same: the `analysis` member is the same object in every report of one snapshot
/// under one configuration (spec `http-api`, "Response envelope").
#[must_use]
pub fn report(snapshot: &Snapshot, config: &AnalysisConfig) -> CoverageReport {
    Envelope {
        tool_version: TOOL_VERSION.to_owned(),
        snapshot: SnapshotInfo::of(snapshot),
        analysis: AnalysisInfo::with_labels(config, snapshot),
        data: coverage(snapshot, config),
    }
}

fn coverage(snapshot: &Snapshot, config: &AnalysisConfig) -> Coverage {
    let content = &snapshot.content;
    // By id: every list below comes out ordered by entity ref.
    let nodes: BTreeMap<&str, &Node> = content
        .nodes
        .iter()
        .map(|node| (node.id.as_str(), node))
        .collect();
    let of_kind = |kind: &str| -> Vec<&Node> {
        nodes
            .values()
            .copied()
            .filter(|node| node.kind == kind)
            .collect()
    };
    let components = of_kind(COMPONENT);
    let apis = of_kind(API);
    let resources = of_kind(RESOURCE);
    let mut tally = Tally::new(&nodes);

    let entities = entities(snapshot, &nodes, config, &mut tally);

    // Dependency edges, self-relations left out.
    let dependency: Vec<&Edge> = content
        .edges
        .iter()
        .filter(|edge| DEPENDENCY_CLASSES.contains(&edge.class) && edge.source != edge.target)
        .collect();
    let sources: BTreeSet<&str> = dependency.iter().map(|edge| edge.source.as_str()).collect();
    let targets: BTreeSet<&str> = dependency.iter().map(|edge| edge.target.as_str()).collect();

    let is_excluded = |node: &Node| {
        node.entity_type
            .as_ref()
            .is_some_and(|declared| config.excluded_types.contains(declared))
    };
    let in_scope: Vec<&Node> = components
        .iter()
        .copied()
        .filter(|node| !is_excluded(node))
        .collect();
    let with_outgoing = select(&in_scope, |id| sources.contains(id));
    let with_incoming = select(&in_scope, |id| targets.contains(id));
    let untouched = |id: &str| !sources.contains(id) && !targets.contains(id);
    let components_without_edge = select(&in_scope, untouched);
    let resources_without_edge = select(&resources, untouched);
    let resources_without_dependent = select(&resources, |id| !targets.contains(id));

    tally.add(
        "components.in-scope",
        "Components in scope (type not excluded)",
        None,
        None,
        Tally::nodes(&in_scope),
    );
    tally.add(
        "components.with-outgoing-edge",
        "Components with at least one outgoing dependency edge",
        None,
        Some("components.in-scope"),
        Tally::nodes(&with_outgoing),
    );
    tally.add(
        "components.with-incoming-edge",
        "Components with at least one incoming dependency edge",
        None,
        Some("components.in-scope"),
        Tally::nodes(&with_incoming),
    );
    tally.add(
        "components.without-dependency-edge",
        "Components with no dependency edge",
        None,
        None,
        Tally::nodes(&components_without_edge),
    );
    tally.add(
        "resources.without-dependency-edge",
        "Resources with no dependency edge",
        None,
        None,
        Tally::nodes(&resources_without_edge),
    );
    tally.add(
        "resources.without-dependent",
        "Resources nobody depends on",
        None,
        None,
        Tally::nodes(&resources_without_dependent),
    );
    let dependency_edges = DependencyEdges {
        classes: DEPENDENCY_CLASSES
            .iter()
            .map(|class| class.as_str().to_owned())
            .collect(),
        components_in_scope: count(in_scope.len()),
        with_outgoing: share(&with_outgoing, in_scope.len()),
        with_incoming: share(&with_incoming, in_scope.len()),
        components_without_edge: entity_list(&components_without_edge),
        resources_without_edge: entity_list(&resources_without_edge),
        resources_without_dependent: entity_list(&resources_without_dependent),
    };

    let apis = api_measures(content, &apis, &dependency, &mut tally);
    let relations = relations(content, &mut tally);
    let findings = findings(content, &mut tally);

    let without = |kinds: &[&str], attribute: &dyn Fn(&Node) -> bool| -> Vec<&Node> {
        nodes
            .values()
            .copied()
            .filter(|node| kinds.contains(&node.kind.as_str()) && !attribute(node))
            .collect()
    };
    let without_owner = without(&OWNED_KINDS, &|node| node.owner.is_some());
    let without_system = without(&SYSTEM_KINDS, &|node| node.system.is_some());
    tally.add(
        "entities.without-owner",
        "Entities that declare no owner",
        None,
        None,
        Tally::nodes(&without_owner),
    );
    tally.add(
        "entities.without-system",
        "Components, APIs and resources that declare no system",
        None,
        None,
        Tally::nodes(&without_system),
    );
    let attributes = Attributes {
        without_owner: entity_list(&without_owner),
        without_system: entity_list(&without_system),
    };

    let mut type_filter = Vec::new();
    for excluded in &config.excluded_types {
        let matching: Vec<&Node> = components
            .iter()
            .copied()
            .filter(|node| node.entity_type.as_ref() == Some(excluded))
            .collect();
        tally.add(
            format!("components.excluded.{excluded}"),
            "Components excluded by the type filter, type",
            Some(excluded),
            None,
            Tally::nodes(&matching),
        );
        type_filter.push(ExcludedType {
            entity_type: excluded.clone(),
            count: count(matching.len()),
            entities: matching.iter().map(|node| entity(node)).collect(),
        });
    }

    Coverage {
        entities,
        dependency_edges,
        apis,
        relations,
        findings,
        attributes,
        type_filter,
        breakdown: tally.finish(),
    }
}

fn entities(
    snapshot: &Snapshot,
    nodes: &BTreeMap<&str, &Node>,
    config: &AnalysisConfig,
    tally: &mut Tally<'_>,
) -> Entities {
    let content = &snapshot.content;
    let mut in_snapshot: BTreeMap<&str, Vec<&Node>> = BTreeMap::new();
    for node in nodes.values() {
        in_snapshot
            .entry(node.kind.as_str())
            .or_default()
            .push(node);
    }
    tally.add(
        "entities",
        "Entities in the snapshot",
        None,
        None,
        nodes.keys().copied(),
    );

    let kind_names: BTreeSet<&str> = content
        .kind_counts
        .keys()
        .map(String::as_str)
        .chain(in_snapshot.keys().copied())
        .collect();
    let mut kinds = Vec::new();
    for kind in kind_names {
        let of_kind = in_snapshot.get(kind).map_or(&[][..], Vec::as_slice);
        if !of_kind.is_empty() {
            tally.add(
                format!("entities.kind.{kind}"),
                "Entities in the snapshot of kind",
                Some(kind),
                None,
                Tally::nodes(of_kind),
            );
        }
        kinds.push(KindCount {
            kind: kind.to_owned(),
            declared: content.kind_counts.get(kind).copied().unwrap_or(0),
            in_snapshot: count(of_kind.len()),
            ingested: snapshot
                .meta
                .kinds_ingested
                .iter()
                .any(|ingested| ingested == kind),
        });
    }

    let mut types = |kind: &str, family: &str, label: &str, untyped: &str, filtered: bool| {
        let mut by_type: BTreeMap<Option<&str>, Vec<&Node>> = BTreeMap::new();
        for node in in_snapshot.get(kind).map_or(&[][..], Vec::as_slice) {
            by_type
                .entry(node.entity_type.as_deref())
                .or_default()
                .push(node);
        }
        let mut rows = Vec::new();
        // `None` sorts first: the entities without a type are moved to the end.
        let typed = by_type.iter().filter(|(declared, _)| declared.is_some());
        let untyped_rows = by_type.iter().filter(|(declared, _)| declared.is_none());
        for (declared, of_type) in typed.chain(untyped_rows) {
            match declared {
                Some(declared) => tally.add(
                    format!("{family}.type.{declared}"),
                    label,
                    Some(declared),
                    None,
                    Tally::nodes(of_type),
                ),
                None => tally.add(
                    format!("{family}.untyped"),
                    untyped,
                    None,
                    None,
                    Tally::nodes(of_type),
                ),
            }
            rows.push(TypeCount {
                entity_type: declared.map(str::to_owned),
                count: count(of_type.len()),
                excluded: filtered
                    && declared.is_some_and(|declared| config.excluded_types.contains(declared)),
            });
        }
        rows
    };
    let component_types = types(
        COMPONENT,
        "components",
        "Components of type",
        "Components that declare no type",
        true,
    );
    let api_types = types(
        API,
        "apis",
        "APIs of type",
        "APIs that declare no type",
        false,
    );
    let resource_types = types(
        RESOURCE,
        "resources",
        "Resources of type",
        "Resources that declare no type",
        false,
    );

    Entities {
        declared: content.kind_counts.values().sum(),
        in_snapshot: count(nodes.len()),
        kinds,
        component_types,
        api_types,
        resource_types,
    }
}

fn api_measures(
    content: &Content,
    apis: &[&Node],
    dependency: &[&Edge],
    tally: &mut Tally<'_>,
) -> Apis {
    let mut providers: BTreeMap<&str, BTreeSet<&str>> = BTreeMap::new();
    let mut consumed: BTreeSet<&str> = BTreeSet::new();
    for edge in dependency {
        match edge.class {
            EdgeClass::ApiProvision => {
                providers
                    .entry(edge.source.as_str())
                    .or_default()
                    .insert(edge.target.as_str());
            }
            EdgeClass::ApiConsumption | EdgeClass::Technical => {
                consumed.insert(edge.target.as_str());
            }
            _ => {}
        }
    }
    let provider_count = |node: &Node| providers.get(node.id.as_str()).map_or(0, BTreeSet::len);
    let select = |keep: &dyn Fn(&Node) -> bool| -> Vec<&Node> {
        apis.iter().copied().filter(|node| keep(node)).collect()
    };
    let without_provider = select(&|node| provider_count(node) == 0);
    let without_consumer = select(&|node| !consumed.contains(node.id.as_str()));
    let several = select(&|node| provider_count(node) > 1);
    tally.add(
        "apis.without-provider",
        "APIs declared with no provider",
        None,
        None,
        Tally::nodes(&without_provider),
    );
    tally.add(
        "apis.without-consumer",
        "APIs declared with no consumer",
        None,
        None,
        Tally::nodes(&without_consumer),
    );
    tally.add(
        "apis.with-several-providers",
        "APIs declared with several providers",
        None,
        None,
        Tally::nodes(&several),
    );

    // Status and format of each API, in ref order.
    let mut by_status: BTreeMap<&str, Vec<&Node>> = BTreeMap::new();
    let mut by_format: BTreeMap<&str, Vec<&Node>> = BTreeMap::new();
    let mut not_usable_nodes: Vec<&Node> = Vec::new();
    let mut not_usable = Vec::new();
    for node in apis {
        let (status, format, reason) = match content.definitions.get(&node.id) {
            Some(definition) => (
                status_name(definition.status),
                format_name(definition.format),
                definition.reason.as_str(),
            ),
            None => (
                STATUS_NOT_RECORDED,
                format_name(DefinitionFormat::Unknown),
                "the snapshot holds no definition record for this API",
            ),
        };
        by_status.entry(status).or_default().push(node);
        by_format.entry(format).or_default().push(node);
        let usable = status == status_name(ParseStatus::Parsed)
            || status == status_name(ParseStatus::Partial);
        if !usable {
            not_usable_nodes.push(node);
            not_usable.push(UnusableDefinition {
                entity_ref: node.id.clone(),
                title: node.title.clone(),
                status: status.to_owned(),
                format: format.to_owned(),
                reason: reason.to_owned(),
            });
        }
    }
    let mut status_rows = Vec::new();
    let recorded = STATUSES.iter().map(|status| status_name(*status));
    let unrecorded = by_status
        .contains_key(STATUS_NOT_RECORDED)
        .then_some(STATUS_NOT_RECORDED);
    for status in recorded.chain(unrecorded) {
        let of_status = by_status.get(status).map_or(&[][..], Vec::as_slice);
        tally.add(
            format!("apis.definition.status.{status}"),
            "APIs whose definition has the status",
            Some(status),
            None,
            Tally::nodes(of_status),
        );
        status_rows.push(NamedCount {
            name: status.to_owned(),
            count: count(of_status.len()),
        });
    }
    let mut format_rows = Vec::new();
    for (format, of_format) in &by_format {
        tally.add(
            format!("apis.definition.format.{format}"),
            "APIs whose definition was detected as",
            Some(format),
            None,
            Tally::nodes(of_format),
        );
        format_rows.push(NamedCount {
            name: (*format).to_owned(),
            count: count(of_format.len()),
        });
    }
    tally.add(
        "apis.definition.not-usable",
        "APIs whose definition is neither parsed nor partial",
        None,
        None,
        Tally::nodes(&not_usable_nodes),
    );

    Apis {
        count: count(apis.len()),
        without_provider: entity_list(&without_provider),
        without_consumer: entity_list(&without_consumer),
        with_several_providers: MultiProviderApis {
            count: count(several.len()),
            apis: several
                .iter()
                .map(|node| MultiProviderApi {
                    entity_ref: node.id.clone(),
                    title: node.title.clone(),
                    providers: providers
                        .get(node.id.as_str())
                        .map(|providers| providers.iter().map(|&p| p.to_owned()).collect())
                        .unwrap_or_default(),
                })
                .collect(),
        },
        definitions: Definitions {
            by_status: status_rows,
            by_format: format_rows,
            not_usable: UnusableDefinitions {
                count: count(not_usable.len()),
                apis: not_usable,
            },
        },
    }
}

fn relations(content: &Content, tally: &mut Tally<'_>) -> Relations {
    // Relation type, then class: the sources of the edges that carry the type.
    let mut stored: BTreeMap<(&str, EdgeClass), Vec<&str>> = BTreeMap::new();
    for edge in &content.edges {
        for declared in &edge.declared {
            stored
                .entry((declared.as_str(), edge.class))
                .or_default()
                .push(edge.source.as_str());
        }
    }
    let mut rows = Vec::new();
    for ((relation_type, class), sources) in &stored {
        tally.add(
            format!("relations.{class}.{relation_type}"),
            &format!("Stored edges of class {class} declared as"),
            Some(relation_type),
            None,
            sources.iter().copied(),
        );
        rows.push(RelationCount {
            relation_type: (*relation_type).to_owned(),
            class: class.as_str().to_owned(),
            count: count(sources.len()),
        });
    }
    Relations {
        stored: rows,
        organisation: ORGANISATION_RELATIONS
            .iter()
            .map(|&name| name.to_owned())
            .collect(),
    }
}

fn findings(content: &Content, tally: &mut Tally<'_>) -> Vec<FindingKind> {
    let mut by_kind: BTreeMap<&str, Vec<FindingEntry>> = BTreeMap::new();
    for found in &content.findings {
        by_kind
            .entry(found.kind.as_str())
            .or_default()
            .push(FindingEntry {
                subject: found.subject.clone(),
                detail: found.detail.clone(),
            });
    }
    let others: Vec<&str> = by_kind
        .keys()
        .copied()
        .filter(|kind| !FINDING_KINDS.contains(kind))
        .collect();
    let mut kinds = Vec::new();
    for kind in FINDING_KINDS.iter().copied().chain(others) {
        let mut entries = by_kind.get(kind).cloned().unwrap_or_default();
        entries.sort_unstable_by(|a, b| (&a.subject, &a.detail).cmp(&(&b.subject, &b.detail)));
        tally.add(
            format!("findings.{kind}"),
            "Findings of kind",
            Some(kind),
            None,
            entries.iter().map(|entry| entry.subject.as_str()),
        );
        kinds.push(FindingKind {
            kind: kind.to_owned(),
            count: count(entries.len()),
            note: (kind == finding::DANGLING).then(|| DANGLING_NOTE.to_owned()),
            findings: entries,
        });
    }
    kinds
}

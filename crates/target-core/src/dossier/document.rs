//! The dossier as a document a person reads: the ten sections of the JSON document, in
//! order, with the same counts, and nothing the JSON document does not hold. The Markdown
//! and the table are both renderings of [`document`].
//!
//! Wording (spec `target-dossier`, "Dossier wording rules"; brief §6;
//! `docs/explanation/decisions/0011-upper-bound-wording.md`): every impact count stands in a column or on a
//! line that says "upper bound over declared dependencies"; the label is "Potential SPOF";
//! what is read from the catalog is "declared"; a connectivity finding is worded as
//! connectivity of the declared graph, never as impact.
//!
//! Every id, title, type and operation is a [`catalog`] span: untrusted text that no
//! renderer lets become markup.

use crate::document::{Block, Document, Line, catalog, text};
use crate::dto::dossier::{
    ApiSurface, Confidence, Dossier, EdgeDirection, EdgeSurface, Entities, Exposure, Ids, Impact,
    Part, ResourceSurface, Supporting, Why,
};
use crate::dto::targets::{Evidence, Label, LabelId, UPPER_BOUND};
use crate::model::{DefinitionFormat, Operation};

use super::status_name;

/// How many ids of a list and how many rows of a table the table and Markdown formats show
/// when nothing else is asked. The JSON document always holds them all.
pub const DEFAULT_LIST_LIMIT: usize = 20;

/// What a cell holds when there is nothing to say.
const NOTHING: &str = "-";

/// What stands for an attribute the entity does not declare.
const NOT_DECLARED: &str = "not declared";

/// The first `limit` items of a list, and how many are left out; zero shows them all.
fn capped<T>(items: &[T], limit: usize) -> (&[T], usize) {
    if limit == 0 || items.len() <= limit {
        (items, 0)
    } else {
        (&items[..limit], items.len() - limit)
    }
}

fn paragraph(wording: impl Into<String>) -> Block {
    Block::Paragraph(vec![text(wording)])
}

fn heading(level: u8, wording: impl Into<String>) -> Block {
    Block::Heading {
        level,
        line: vec![text(wording)],
    }
}

fn number(value: u64) -> Line {
    vec![text(value.to_string())]
}

fn more(left_out: usize, total: usize, what: &str) -> Block {
    paragraph(format!(
        "{left_out} more {what} not shown ({total} in total). The JSON document lists them all."
    ))
}

/// Refs, separated by commas, capped; `none` for an empty list.
fn refs(line: &mut Line, ids: &[String], limit: usize) {
    let (shown, left_out) = capped(ids, limit);
    for (position, id) in shown.iter().enumerate() {
        if position > 0 {
            line.push(text(", "));
        }
        line.push(catalog(id.clone()));
    }
    if left_out > 0 {
        line.push(text(format!(" and {left_out} more")));
    }
    if ids.is_empty() {
        line.push(text("none"));
    }
}

/// `<count>: <refs>`, or `0`.
fn counted(ids: &Ids, limit: usize) -> Line {
    let mut line = vec![text(ids.count.to_string())];
    if !ids.ids.is_empty() {
        line.push(text(": "));
        refs(&mut line, &ids.ids, limit);
    }
    line
}

fn listed(ids: &[String], limit: usize) -> Line {
    let mut line = Vec::new();
    refs(&mut line, ids, limit);
    line
}

fn entity_refs(entities: &Entities) -> Vec<String> {
    entities
        .entities
        .iter()
        .map(|entity| entity.entity_ref.clone())
        .collect()
}

/// A declared value, or "not declared".
fn declared(value: Option<&str>) -> Line {
    value.map_or_else(|| vec![text(NOT_DECLARED)], |value| vec![catalog(value)])
}

/// The kind of an entity as people write it: `Resource`, `API`.
fn kind_text(kind: &str) -> String {
    if kind == "api" {
        return "API".to_owned();
    }
    let mut letters = kind.chars();
    letters.next().map_or_else(String::new, |first| {
        first.to_uppercase().chain(letters).collect()
    })
}

fn plural(count: u64, one: &str, many: &str) -> String {
    format!("{count} {}", if count == 1 { one } else { many })
}

/// `rank 1 of 10 (top 5 percent: rank 1 or better)`.
fn rank_text(rank: u64, population: u64, top_percent: u32, top_rank: u64) -> String {
    format!("rank {rank} of {population} (top {top_percent} percent: rank {top_rank} or better)")
}

fn target(blocks: &mut Vec<Block>, dossier: &Dossier) {
    let target = &dossier.target;
    blocks.push(heading(2, "Target"));
    let mut facts: Vec<(String, Line)> = vec![
        (
            "Entity".to_owned(),
            vec![catalog(target.entity_ref.clone())],
        ),
        ("Kind".to_owned(), vec![text(kind_text(&target.kind))]),
    ];
    if let Some(title) = &target.title {
        facts.push(("Declared title".to_owned(), vec![catalog(title.clone())]));
    }
    facts.extend([
        (
            "Declared type".to_owned(),
            declared(target.entity_type.as_deref()),
        ),
        (
            "Declared owner".to_owned(),
            declared(target.owner.as_deref()),
        ),
        (
            "Declared system".to_owned(),
            declared(target.system.as_deref()),
        ),
        (
            "Domain declared by the system".to_owned(),
            declared(target.domain.as_deref()),
        ),
        (
            "Declared lifecycle".to_owned(),
            declared(target.lifecycle.as_deref()),
        ),
    ]);
    if target.platform {
        facts.push((
            "Platform entity".to_owned(),
            vec![text("marked by the operator; the mark changes no value")],
        ));
    }
    facts.push((
        "Entity page".to_owned(),
        target.entity_page.url.as_ref().map_or_else(
            || vec![text(target.entity_page.note.clone())],
            |url| vec![catalog(url.clone())],
        ),
    ));
    blocks.push(Block::Facts(facts));
}

fn snapshot(blocks: &mut Vec<Block>, dossier: &Dossier) {
    let snapshot = &dossier.snapshot;
    blocks.push(heading(2, "Snapshot"));
    blocks.push(Block::Facts(vec![
        ("Snapshot".to_owned(), vec![catalog(snapshot.id.as_str())]),
        (
            "First ingested".to_owned(),
            vec![catalog(snapshot.first_ingested_at.clone())],
        ),
        (
            "Catalog read".to_owned(),
            vec![catalog(snapshot.catalog_url.clone())],
        ),
        (
            "Ingested by tool version".to_owned(),
            vec![catalog(snapshot.tool_version.clone())],
        ),
        (
            "Catalog seen to change during the ingest".to_owned(),
            vec![text(if snapshot.drift { "yes" } else { "no" })],
        ),
    ]));
}

fn configuration(blocks: &mut Vec<Block>, dossier: &Dossier) {
    let analysis = &dossier.analysis;
    blocks.push(heading(2, "Analysis configuration"));
    let mut excluded: Line = Vec::new();
    for (index, excluded_type) in analysis.excluded_types.iter().enumerate() {
        if index > 0 {
            excluded.push(text(", "));
        }
        let matched = analysis
            .excluded_counts
            .get(excluded_type)
            .copied()
            .unwrap_or(0);
        excluded.push(catalog(excluded_type.clone()));
        excluded.push(text(format!(" ({matched} excluded)")));
    }
    if excluded.is_empty() {
        excluded.push(text("none configured: no type was excluded"));
    }
    let thresholds = &analysis.thresholds;
    let mut platform: Line = Vec::new();
    if analysis.platform_entities.is_empty() {
        platform.push(text("none configured"));
    } else {
        refs(&mut platform, &analysis.platform_entities, 0);
    }
    blocks.push(Block::Facts(vec![
        (
            "Tool version".to_owned(),
            vec![text(analysis.tool_version.clone())],
        ),
        ("Excluded component types".to_owned(), excluded),
        (
            "Nodes of an excluded type".to_owned(),
            vec![text(format!(
                "{} (crossed by dependency chains, never a target, in no count)",
                analysis.excluded_nodes
            ))],
        ),
        (
            "Label thresholds".to_owned(),
            vec![text(format!(
                "top percent (p) {}, fan-in floor {}, fan-out floor {}, transit floor {}, \
                 Potential SPOF floor {}, separated floor (s) {}",
                thresholds.top_percent,
                thresholds.fan_in_floor,
                thresholds.fan_out_floor,
                thresholds.transit_floor,
                thresholds.potential_spof_floor,
                thresholds.separated_floor
            ))],
        ),
        ("Platform entities".to_owned(), platform),
        (
            "Dependency edges listed".to_owned(),
            vec![text(format!("at most {}", analysis.edge_limit))],
        ),
        (
            "Neighbour share threshold".to_owned(),
            vec![text(analysis.neighbor_share_threshold.to_string())],
        ),
    ]));
}

/// The evidence of a label of the target, as named values: the numbers of the evidence and
/// the whole lists of `supporting`.
fn why_facts(why: &Why, limit: usize) -> Vec<(String, Line)> {
    let supporting: &Supporting = &why.supporting;
    let mut facts: Vec<(String, Line)> = Vec::new();
    let mut fact = |name: &str, line: Line| facts.push((name.to_owned(), line));
    match &why.label.evidence {
        Evidence::Rank {
            metric,
            value,
            floor,
            top_percent,
            top_rank,
            rank,
            population,
            ids: _,
        } => {
            fact(
                "Value",
                vec![text(format!(
                    "{metric} {value}, at least the floor of {floor}"
                ))],
            );
            fact(
                "Rank",
                vec![text(rank_text(*rank, *population, *top_percent, *top_rank))],
            );
            fact(
                if why.id() == LabelId::FanOutHub {
                    "Direct dependencies"
                } else {
                    "Direct dependents"
                },
                counted(&supporting.nodes, limit),
            );
        }
        Evidence::Transit {
            betweenness,
            before_normalization,
            floor,
            top_percent,
            top_rank,
            rank,
            population,
            fan_in,
            fan_out,
            edge_ids: _,
        } => {
            fact(
                "Value",
                vec![text(format!(
                    "transit of declared dependency chains: betweenness {betweenness} \
                     ({before_normalization} before normalization, at least the transit floor \
                     of {floor})"
                ))],
            );
            fact(
                "Rank",
                vec![text(rank_text(*rank, *population, *top_percent, *top_rank))],
            );
            if let (Some(fan_in), Some(fan_out)) = (fan_in, fan_out) {
                fact(
                    "Neighbours",
                    vec![text(format!("fan-in {fan_in}, fan-out {fan_out}"))],
                );
            }
        }
        Evidence::Separation { .. } => {
            let mut line = Vec::new();
            separation(&mut line, &why.label, limit);
            fact("Value", line);
        }
        Evidence::Cycle {
            group,
            size,
            excluded_type_members,
            through_multi_provider_api,
        } => {
            let mut line = vec![
                text(format!(
                    "declared dependencies form a cycle of {size} nodes, "
                )),
                catalog(group.clone()),
            ];
            if *excluded_type_members > 0 {
                line.push(text(format!(
                    "; {excluded_type_members} of an excluded type"
                )));
            }
            if *through_multi_provider_api {
                line.push(text("; through a multi-provider API"));
            }
            fact("Cycle", line);
            fact("Members", counted(&supporting.nodes, limit));
        }
        Evidence::Sharing { .. } => {
            fact(
                if why.id() == LabelId::SharedApi {
                    "Declared consumers"
                } else {
                    "Direct dependents"
                },
                counted(&supporting.nodes, limit),
            );
            fact(
                "Declared systems among them",
                counted(&supporting.systems, limit),
            );
            fact(
                "Declared owners among them",
                counted(&supporting.owners, limit),
            );
        }
        Evidence::BlastRadius {
            value,
            qualifier,
            floor,
            systems: _,
            owners: _,
            through_multi_provider_api,
        } => {
            fact(
                "Value",
                vec![text(format!(
                    "blast radius {value}, {qualifier}, at least the Potential SPOF floor of \
                     {floor}"
                ))],
            );
            fact(
                "Transitive dependents (upper bound over declared dependencies)",
                counted(&supporting.nodes, limit),
            );
            fact(
                "Declared systems among them",
                counted(&supporting.systems, limit),
            );
            fact(
                "Declared owners among them",
                counted(&supporting.owners, limit),
            );
            if !through_multi_provider_api.is_empty() {
                fact(
                    "Through a multi-provider API",
                    vec![text(format!(
                        "{} (named in the impact section)",
                        through_multi_provider_api.total
                    ))],
                );
            }
        }
    }
    facts
}

/// The evidence of a `cluster-coupling`: connectivity of the declared graph, never impact.
fn separation(line: &mut Line, label: &Label, limit: usize) {
    if let Evidence::Separation {
        separated,
        pieces,
        floor,
        island,
        island_size,
        edge_ids: _,
    } = &label.evidence
    {
        let (shown, left_out) = capped(pieces, limit);
        let mut sizes: Vec<String> = shown.iter().map(ToString::to_string).collect();
        if left_out > 0 {
            sizes.push(format!("{left_out} more"));
        }
        line.push(text(format!(
            "connectivity of the declared graph, direction dropped: without it, {separated} \
             nodes are outside the largest piece (at least s = {floor}); pieces of {} out of \
             the {island_size} nodes of ",
            sizes.join(" and ")
        )));
        line.push(catalog(island.clone()));
    }
}

/// One label of a dependency edge, as one line after the edge.
fn edge_label(edge: &EdgeSurface, label: &Label, limit: usize) -> Line {
    let mut line = vec![
        catalog(edge.source.clone()),
        text(" requires "),
        catalog(edge.target.clone()),
        text(format!(", {}: ", label.display_text)),
    ];
    match &label.evidence {
        Evidence::Transit {
            betweenness,
            before_normalization,
            floor,
            top_percent,
            top_rank,
            rank,
            population,
            ..
        } => line.push(text(format!(
            "transit of declared dependency chains: edge betweenness {betweenness} \
             ({before_normalization} before normalization, at least the transit floor of \
             {floor}), {}",
            rank_text(*rank, *population, *top_percent, *top_rank)
        ))),
        Evidence::Separation { .. } => separation(&mut line, label, limit),
        // No other label is carried by an edge: the rule says what it is.
        Evidence::Rank { .. }
        | Evidence::Cycle { .. }
        | Evidence::Sharing { .. }
        | Evidence::BlastRadius { .. } => line.push(text(label.rule.clone())),
    }
    line
}

fn why(blocks: &mut Vec<Block>, dossier: &Dossier, limit: usize) {
    blocks.push(heading(2, "Why"));
    if dossier.why.is_empty() {
        blocks.push(paragraph(
            "The target carries no label under these thresholds.",
        ));
        return;
    }
    blocks.push(paragraph(format!(
        "{}. Each label is one rule on the declared graph, with its evidence; there is no \
         combined score.",
        plural(
            u64::try_from(dossier.why.len()).unwrap_or(u64::MAX),
            "label",
            "labels"
        )
    )));
    for why in &dossier.why {
        blocks.push(heading(3, why.label.display_text.clone()));
        blocks.push(paragraph(why.label.rule.clone()));
        blocks.push(Block::Facts(why_facts(why, limit)));
    }
}

/// The counts of one map as rows of the breakdown table.
fn breakdown_rows(
    rows: &mut Vec<Vec<Line>>,
    attribute: &str,
    counts: &std::collections::BTreeMap<String, u64>,
    undeclared: u64,
) {
    for (value, &nodes) in counts {
        rows.push(vec![
            vec![text(attribute)],
            vec![catalog(value.clone())],
            number(nodes),
        ]);
    }
    if undeclared > 0 {
        rows.push(vec![
            vec![text(attribute)],
            vec![text("none declared")],
            number(undeclared),
        ]);
    }
}

fn impact(blocks: &mut Vec<Block>, impact: &Impact, limit: usize) {
    blocks.push(heading(2, format!("Impact, {}", impact.qualifier)));
    blocks.push(paragraph(format!(
        "What requires the target, directly and through chains of declared dependencies. \
         Every declared dependency is read as required, so each count is an {}: what nobody \
         declared is not in it.",
        impact.qualifier
    )));
    let row = |name: &str, count: u64, ids: &[String]| {
        vec![vec![text(name)], number(count), listed(ids, limit)]
    };
    let transitive = entity_refs(&impact.transitive);
    blocks.push(Block::Table {
        headers: vec![
            "Impact".to_owned(),
            format!("Count ({UPPER_BOUND})"),
            "Declared entities".to_owned(),
        ],
        numeric: vec![false, true, false],
        rows: vec![
            row("Direct dependents", impact.direct.count, &impact.direct.ids),
            row(
                "Dependents reached through an excluded type",
                impact.via_excluded_type.count,
                &impact.via_excluded_type.ids,
            ),
            row(
                "Transitive dependents (blast radius)",
                impact.transitive.count,
                &transitive,
            ),
            row(
                "Declared systems of the transitive dependents",
                impact.systems.count,
                &impact.systems.ids,
            ),
            row(
                "Declared domains of the transitive dependents",
                impact.domains.count,
                &impact.domains.ids,
            ),
            row(
                "Declared owners of the transitive dependents",
                impact.owners.count,
                &impact.owners.ids,
            ),
        ],
    });

    let mut rows: Vec<Vec<Line>> = Vec::new();
    for (kind, &nodes) in &impact.by_kind {
        rows.push(vec![
            vec![text("kind")],
            vec![text(kind_text(kind))],
            number(nodes),
        ]);
    }
    breakdown_rows(
        &mut rows,
        "declared system",
        &impact.by_system,
        impact.undeclared_system,
    );
    breakdown_rows(&mut rows, "declared domain", &impact.by_domain, 0);
    breakdown_rows(
        &mut rows,
        "declared owner",
        &impact.by_owner,
        impact.undeclared_owner,
    );
    if !rows.is_empty() {
        blocks.push(heading(
            3,
            format!("Transitive dependents by kind and declared attribute, {UPPER_BOUND}"),
        ));
        let (shown, left_out) = capped(&rows, limit);
        blocks.push(Block::Table {
            headers: vec![
                "Counted by".to_owned(),
                "Value".to_owned(),
                format!("Transitive dependents ({UPPER_BOUND})"),
            ],
            numeric: vec![false, false, true],
            rows: shown.to_vec(),
        });
        if left_out > 0 {
            blocks.push(more(left_out, rows.len(), "counts"));
        }
    }
    if impact.through_excluded_type.count > 0 {
        let mut line = vec![text(
            "Excluded types crossed: the chains of declared dependencies that reach the \
             target pass through these nodes of an excluded type, which are in no count: ",
        )];
        refs(&mut line, &impact.through_excluded_type.ids, limit);
        line.push(text("."));
        blocks.push(Block::Paragraph(line));
    }
    for api in &impact.through_multi_provider_api {
        let mut line = vec![
            text("The result passes through the multi-provider API "),
            catalog(api.api.clone()),
            text(", whose declared providers are "),
        ];
        refs(&mut line, &api.providers.ids, limit);
        line.push(text(
            ". Each declared provider is read as required. The catalog does not say whether \
             one of them suffices: the meaning of this part of the result is ambiguous.",
        ));
        blocks.push(Block::Paragraph(line));
    }
}

fn exposure(blocks: &mut Vec<Block>, exposure: &Exposure, limit: usize) {
    blocks.push(heading(2, "Exposure"));
    blocks.push(paragraph(
        "What the target itself requires, directly and through chains of declared \
         dependencies.",
    ));
    let row = |name: &str, count: u64, ids: &[String]| {
        vec![vec![text(name)], number(count), listed(ids, limit)]
    };
    let transitive = entity_refs(&exposure.transitive);
    blocks.push(Block::Table {
        headers: ["Exposure", "Count", "Declared entities"]
            .map(str::to_owned)
            .to_vec(),
        numeric: vec![false, true, false],
        rows: vec![
            row(
                "Direct dependencies",
                exposure.direct.count,
                &exposure.direct.ids,
            ),
            row(
                "Dependencies reached through an excluded type",
                exposure.via_excluded_type.count,
                &exposure.via_excluded_type.ids,
            ),
            row(
                "Transitive dependencies",
                exposure.transitive.count,
                &transitive,
            ),
            row(
                "Shared resources among them",
                exposure.shared_resources.count,
                &exposure.shared_resources.ids,
            ),
        ],
    });
    if exposure.through_excluded_type.count > 0 {
        let mut line = vec![text(
            "Excluded types crossed: the chains of declared dependencies that leave the \
             target pass through these nodes of an excluded type, which are in no count: ",
        )];
        refs(&mut line, &exposure.through_excluded_type.ids, limit);
        line.push(text("."));
        blocks.push(Block::Paragraph(line));
    }
}

/// The two column names of the operations of a format, and the two values of one operation.
const fn operation_columns(format: DefinitionFormat) -> [&'static str; 2] {
    match format {
        DefinitionFormat::Openapi | DefinitionFormat::Unknown => ["Method", "Path"],
        DefinitionFormat::Asyncapi => ["Action", "Channel"],
        DefinitionFormat::Grpc => ["Service", "Method"],
        DefinitionFormat::Graphql => ["Root", "Field"],
    }
}

fn operation_cells(operation: &Operation) -> Vec<Line> {
    let (first, second) = match operation {
        Operation::OpenApi { method, path } => (method, path),
        Operation::AsyncApi { action, channel } => (action, channel),
        Operation::Grpc { service, method } => (service, method),
        Operation::GraphQl { root, field } => (root, field),
    };
    vec![vec![catalog(first.clone())], vec![catalog(second.clone())]]
}

fn api_surface(blocks: &mut Vec<Block>, api: &ApiSurface, limit: usize) {
    blocks.push(Block::Heading {
        level: 3,
        line: vec![
            text(if api.is_target {
                "API, the target itself: "
            } else {
                "API provided by the target: "
            }),
            catalog(api.api.clone()),
        ],
    });
    let mut definition = vec![text(format!(
        "parse status {}",
        status_name(api.definition.status)
    ))];
    if !api.definition.reason.is_empty() {
        definition.push(text(", reason: "));
        definition.push(catalog(api.definition.reason.clone()));
    }
    blocks.push(Block::Facts(vec![
        (
            "Declared type".to_owned(),
            declared(api.api_type.as_deref()),
        ),
        (
            "Declared providers".to_owned(),
            counted(&api.providers, limit),
        ),
        (
            "Consumers".to_owned(),
            counted(&Ids::of(entity_refs(&api.consumers)), limit),
        ),
        ("Definition".to_owned(), definition),
        (
            "Operations stored in the snapshot".to_owned(),
            number(api.operations.count),
        ),
    ]));
    if api.operations.operations.is_empty() {
        return;
    }
    let (shown, left_out) = capped(&api.operations.operations, limit);
    blocks.push(Block::Table {
        headers: operation_columns(api.definition.format)
            .map(str::to_owned)
            .to_vec(),
        numeric: vec![false, false],
        rows: shown.iter().map(operation_cells).collect(),
    });
    if left_out > 0 {
        blocks.push(more(
            left_out,
            api.operations.operations.len(),
            "operations",
        ));
    }
    blocks.push(paragraph(
        "Operations are listed in the order of the snapshot and are not ranked. Each has the \
         position of its API: the consumers above are those of the API, and the catalog does \
         not say which operation a consumer uses.",
    ));
}

fn resource_surface(blocks: &mut Vec<Block>, resource: &ResourceSurface, limit: usize) {
    blocks.push(Block::Heading {
        level: 3,
        line: vec![
            text(if resource.is_target {
                "Resource, the target itself: "
            } else {
                "Resource the target requires directly: "
            }),
            catalog(resource.resource.clone()),
        ],
    });
    let mut facts = vec![(
        "Declared type".to_owned(),
        declared(resource.resource_type.as_deref()),
    )];
    if resource.shared {
        facts.push((
            "Label".to_owned(),
            vec![text(LabelId::SharedResource.display_text())],
        ));
    }
    facts.push((
        if resource.is_target {
            "Entities that require it directly".to_owned()
        } else {
            "Other entities that require it directly".to_owned()
        },
        number(resource.required_by.count),
    ));
    blocks.push(Block::Facts(facts));
    if resource.required_by.entities.is_empty() {
        return;
    }
    let (shown, left_out) = capped(&resource.required_by.entities, limit);
    blocks.push(Block::Table {
        headers: ["Requires it directly", "Declared system", "Declared owner"]
            .map(str::to_owned)
            .to_vec(),
        numeric: vec![false, false, false],
        rows: shown
            .iter()
            .map(|entity| {
                vec![
                    vec![catalog(entity.entity_ref.clone())],
                    declared(entity.system.as_deref()),
                    declared(entity.owner.as_deref()),
                ]
            })
            .collect(),
    });
    if left_out > 0 {
        blocks.push(more(
            left_out,
            resource.required_by.entities.len(),
            "entities",
        ));
    }
}

fn edge_surfaces(blocks: &mut Vec<Block>, dossier: &Dossier, limit: usize) {
    let edges = &dossier.surfaces.edges;
    blocks.push(heading(3, "Dependency edges"));
    if edges.total == 0 {
        blocks.push(paragraph("No declared dependency edge touches the target."));
        return;
    }
    blocks.push(paragraph(format!(
        "{} the target, on both sides; {} listed, by edge betweenness and then edge id (at \
         most {}). Each is a declared edge that carries dependency chains: its betweenness \
         counts the shortest chains of declared dependencies that pass over it.",
        if edges.total == 1 {
            "1 declared dependency edge touches".to_owned()
        } else {
            format!("{} declared dependency edges touch", edges.total)
        },
        edges.listed.len(),
        edges.limit
    )));
    blocks.push(Block::Table {
        headers: [
            "Declared edge id",
            "Side",
            "Class",
            "Edge betweenness",
            "Before normalization",
            "Labels",
        ]
        .map(str::to_owned)
        .to_vec(),
        numeric: vec![false, false, false, true, true, false],
        rows: edges
            .listed
            .iter()
            .map(|edge| {
                let names: Vec<&str> = edge
                    .labels
                    .iter()
                    .map(|label| label.display_text.as_str())
                    .collect();
                vec![
                    listed(&edge.edge_ids, 0),
                    vec![text(match (edge.direction, edge.excluded_type_end) {
                        (EdgeDirection::Incoming, false) => "requires the target",
                        (EdgeDirection::Outgoing, false) => "required by the target",
                        (EdgeDirection::Incoming, true) => {
                            "requires the target (source of an excluded type)"
                        }
                        (EdgeDirection::Outgoing, true) => {
                            "required by the target (of an excluded type)"
                        }
                    })],
                    vec![text(edge.classes.join(", "))],
                    vec![text(edge.betweenness.value.to_string())],
                    vec![text(edge.betweenness.before_normalization.to_string())],
                    vec![text(if names.is_empty() {
                        NOTHING.to_owned()
                    } else {
                        names.join(", ")
                    })],
                ]
            })
            .collect(),
    });
    let evidence: Vec<Line> = edges
        .listed
        .iter()
        .flat_map(|edge| {
            edge.labels
                .iter()
                .map(move |label| edge_label(edge, label, limit))
        })
        .collect();
    if !evidence.is_empty() {
        blocks.push(Block::List(evidence));
    }
}

fn surfaces(blocks: &mut Vec<Block>, dossier: &Dossier, limit: usize) {
    let surfaces = &dossier.surfaces;
    blocks.push(heading(2, "Surfaces to probe"));
    if surfaces.apis.is_empty() && surfaces.resources.is_empty() && surfaces.edges.total == 0 {
        blocks.push(paragraph(
            "No surface: the target provides no API, requires no Resource directly and no \
             declared dependency edge touches it.",
        ));
        return;
    }
    for api in &surfaces.apis {
        api_surface(blocks, api, limit);
    }
    for resource in &surfaces.resources {
        resource_surface(blocks, resource, limit);
    }
    edge_surfaces(blocks, dossier, limit);
}

fn questions(blocks: &mut Vec<Block>, dossier: &Dossier) {
    blocks.push(heading(2, "Investigation questions"));
    if dossier.questions.is_empty() {
        blocks.push(paragraph(
            "No question: none of the templates has its evidence on this target.",
        ));
        return;
    }
    blocks.push(paragraph(
        "Fixed templates, filled with ids and counts of the sections above.",
    ));
    blocks.push(Block::List(
        dossier
            .questions
            .iter()
            .map(|question| parts(&question.parts))
            .collect(),
    ));
}

fn unknowns(blocks: &mut Vec<Block>, dossier: &Dossier) {
    blocks.push(heading(2, "Unknowns"));
    blocks.push(paragraph("What the catalog cannot tell about this target."));
    blocks.push(Block::List(
        dossier
            .unknowns
            .iter()
            .map(|unknown| parts(&unknown.parts))
            .collect(),
    ));
}

/// A wording in pieces as one line: the ids as catalog text.
fn parts(parts: &[Part]) -> Line {
    parts
        .iter()
        .map(|part| match part {
            Part::Text(wording) => text(wording.clone()),
            Part::Id(id) => catalog(id.clone()),
        })
        .collect()
}

fn confidence(blocks: &mut Vec<Block>, confidence: &Confidence, limit: usize) {
    blocks.push(heading(2, "Confidence"));
    blocks.push(Block::Facts(vec![(
        "Catalog completeness".to_owned(),
        vec![text(format!(
            "{} ({} of 4 checks failed)",
            confidence.level.as_str(),
            confidence.failed_checks
        ))],
    )]));
    blocks.push(paragraph(confidence.meaning.clone()));
    let result = |passed: bool| vec![text(if passed { "passed" } else { "failed" })];

    let definitions = &confidence.definitions_parsed;
    let mut parsed: Line = Vec::new();
    if definitions.apis.count == 0 {
        parsed.push(text("no API definition to parse"));
    } else {
        parsed.push(text(format!(
            "{} of {} parsed in full",
            definitions.apis.count - definitions.not_parsed.count.min(definitions.apis.count),
            definitions.apis.count
        )));
        if definitions.not_parsed.count > 0 {
            parsed.push(text("; not parsed in full: "));
            refs(&mut parsed, &definitions.not_parsed.ids, limit);
        }
    }

    let neighbours = &confidence.neighbors_declaring;
    let mut share = vec![text(format!(
        "{} of {} (at least a share of {})",
        neighbours.declaring.count, neighbours.neighbors.count, neighbours.threshold
    ))];
    if neighbours.declaring.count > 0 {
        share.push(text(": "));
        refs(&mut share, &neighbours.declaring.ids, limit);
    }

    blocks.push(Block::Table {
        headers: ["Check", "Result", "Input"].map(str::to_owned).to_vec(),
        numeric: vec![false, false, false],
        rows: vec![
            vec![
                vec![text("Owner declared")],
                result(confidence.owner_declared.passed),
                declared(confidence.owner_declared.declared.as_deref()),
            ],
            vec![
                vec![text("System declared")],
                result(confidence.system_declared.passed),
                declared(confidence.system_declared.declared.as_deref()),
            ],
            vec![
                vec![text("Every definition of its own or provided APIs parsed")],
                result(definitions.passed),
                parsed,
            ],
            vec![
                vec![text(
                    "Direct neighbours that declare a dependency edge themselves",
                )],
                result(neighbours.passed),
                share,
            ],
        ],
    });
}

/// The dossier as a document. A list shows its first `list_limit` ids and a table its first
/// `list_limit` rows, each saying how many it leaves out; zero shows them all. Counts are
/// never capped.
#[must_use]
pub fn document(dossier: &Dossier, list_limit: usize) -> Document {
    let mut blocks = vec![Block::Heading {
        level: 1,
        line: vec![
            text("TARGET dossier: "),
            catalog(dossier.target.entity_ref.clone()),
        ],
    }];
    target(&mut blocks, dossier);
    snapshot(&mut blocks, dossier);
    configuration(&mut blocks, dossier);
    why(&mut blocks, dossier, list_limit);
    impact(&mut blocks, &dossier.impact, list_limit);
    exposure(&mut blocks, &dossier.exposure, list_limit);
    surfaces(&mut blocks, dossier, list_limit);
    questions(&mut blocks, dossier);
    unknowns(&mut blocks, dossier);
    confidence(&mut blocks, &dossier.confidence, list_limit);
    Document { blocks }
}

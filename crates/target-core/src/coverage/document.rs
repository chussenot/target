//! The coverage report as a document a person reads: the same measures and the same counts
//! as the response it is built from, and nothing the response does not hold.

use crate::document::{Block, Document, Line, Span, catalog, text};
use crate::dto::coverage::{
    CoverageReport, EntityList, EntityRef, Group, Measure, Membership, Share, TypeCount,
};

/// How many items of a list the table and Markdown formats show when nothing else is asked.
/// The JSON document always holds every item.
pub const DEFAULT_LIST_LIMIT: usize = 25;

struct Builder {
    blocks: Vec<Block>,
    /// The number of items a list shows; zero for all of them.
    list_limit: usize,
}

impl Builder {
    fn heading(&mut self, level: u8, line: Line) {
        self.blocks.push(Block::Heading { level, line });
    }

    fn paragraph(&mut self, wording: &str) {
        self.blocks.push(Block::Paragraph(vec![text(wording)]));
    }

    fn table(&mut self, headers: &[&str], numeric: &[bool], rows: Vec<Vec<Line>>) {
        self.blocks.push(Block::Table {
            headers: headers.iter().map(|&header| header.to_owned()).collect(),
            numeric: numeric.to_vec(),
            rows,
        });
    }

    /// A level 3 heading, an optional note, then the items, capped, or the word "None".
    fn list<T>(
        &mut self,
        heading: Line,
        note: Option<&str>,
        items: &[T],
        line: impl Fn(&T) -> Line,
    ) {
        self.heading(3, heading);
        if items.is_empty() {
            self.paragraph("None.");
            return;
        }
        if let Some(note) = note {
            self.paragraph(note);
        }
        let shown = if self.list_limit == 0 {
            items.len()
        } else {
            items.len().min(self.list_limit)
        };
        let mut lines: Vec<Line> = items[..shown].iter().map(line).collect();
        if shown < items.len() {
            lines.push(vec![text(format!(
                "{} more not shown ({} in total). The JSON document lists them all.",
                items.len() - shown,
                items.len()
            ))]);
        }
        self.blocks.push(Block::List(lines));
    }

    fn entities(&mut self, title: &str, list: &EntityList) {
        self.list(
            counted(title, list.count),
            None,
            &list.entities,
            entity_line,
        );
    }
}

/// `<title> (<total>)`.
fn counted(title: &str, total: u64) -> Line {
    vec![text(format!("{title} ({total})"))]
}

fn entity_line(entity: &EntityRef) -> Line {
    titled(&entity.entity_ref, entity.title.as_deref())
}

fn titled(entity_ref: &str, title: Option<&str>) -> Line {
    let mut line = vec![catalog(entity_ref)];
    if let Some(title) = title {
        line.push(text(", declared title "));
        line.push(catalog(title));
    }
    line
}

fn number(value: u64) -> Line {
    vec![text(value.to_string())]
}

/// `3 of 7 (42.9%)`, from integers only.
pub(super) fn share_text(count: u64, of: u64) -> String {
    if of == 0 {
        return "not applicable (no component in scope)".to_owned();
    }
    let tenths = (u128::from(count) * 1000 + u128::from(of) / 2) / u128::from(of);
    format!("{count} of {of} ({}.{}%)", tenths / 10, tenths % 10)
}

fn share_line(share: &Share) -> Line {
    if share.applicable {
        vec![text(share_text(share.count, share.of))]
    } else {
        vec![text(share_text(0, 0))]
    }
}

fn measure_line(measure: &Measure) -> Line {
    let mut line = vec![text(measure.label.clone())];
    if let Some(qualifier) = &measure.qualifier {
        line.push(text(" "));
        line.push(catalog(qualifier.clone()));
    }
    line
}

fn type_rows(types: &[TypeCount], untyped: &str, filtered: bool) -> Vec<Vec<Line>> {
    types
        .iter()
        .map(|row| {
            let name = match &row.entity_type {
                Some(declared) => vec![catalog(declared.clone())],
                None => vec![text(untyped)],
            };
            let mut cells = vec![name, number(row.count)];
            if filtered {
                cells.push(vec![text(if row.excluded {
                    "excluded"
                } else {
                    "in scope"
                })]);
            }
            cells
        })
        .collect()
}

/// The coverage report as a document. A list shows its first `list_limit` items and says
/// how many it holds; zero shows them all. Counts are never capped.
#[must_use]
#[allow(clippy::too_many_lines)]
pub fn document(report: &CoverageReport, list_limit: usize) -> Document {
    let data = &report.data;
    let mut b = Builder {
        blocks: Vec::new(),
        list_limit,
    };

    b.heading(1, vec![text("TARGET catalog coverage")]);
    let mut excluded: Line = Vec::new();
    for (index, excluded_type) in report.analysis.excluded_types.iter().enumerate() {
        if index > 0 {
            excluded.push(text(", "));
        }
        let matched = report
            .analysis
            .excluded_counts
            .get(excluded_type)
            .copied()
            .unwrap_or(0);
        excluded.push(catalog(excluded_type.clone()));
        excluded.push(text(format!(" ({matched} excluded)")));
    }
    if excluded.is_empty() {
        excluded.push(text("none configured"));
    }
    b.blocks.push(Block::Facts(vec![
        (
            "Snapshot".to_owned(),
            vec![catalog(report.snapshot.id.as_str())],
        ),
        (
            "Snapshot first ingested".to_owned(),
            vec![catalog(report.snapshot.first_ingested_at.clone())],
        ),
        (
            "Snapshot first read from".to_owned(),
            vec![catalog(report.snapshot.catalog_url.clone())],
        ),
        (
            "Snapshot made by tool version".to_owned(),
            vec![catalog(report.snapshot.tool_version.clone())],
        ),
        (
            "Catalog change during the ingest".to_owned(),
            vec![text(if report.snapshot.drift {
                "recorded: the catalog changed while it was read, the counts may mix two states"
            } else {
                "none seen"
            })],
        ),
        (
            "Tool version".to_owned(),
            vec![text(report.tool_version.clone())],
        ),
        ("Excluded component types".to_owned(), excluded),
    ]));
    b.paragraph(
        "This report states what the catalog declares in one snapshot, and what it leaves \
         undeclared. It holds counts and lists, and no assessment: whether the catalog \
         supports the analysis is for the operator to say. Lists are ordered by entity ref.",
    );

    // Entities.
    b.heading(2, vec![text("Entities")]);
    b.paragraph(&format!(
        "The catalog declares {} entities; {} of them are in the snapshot. A kind that is \
         not ingested is counted and nothing else is read from it. A User is in the snapshot \
         only when an entity declares it as its owner.",
        data.entities.declared, data.entities.in_snapshot
    ));
    b.table(
        &["Kind", "Declared entities", "In the snapshot", "Ingested"],
        &[false, true, true, false],
        data.entities
            .kinds
            .iter()
            .map(|kind| {
                vec![
                    vec![catalog(kind.kind.clone())],
                    number(kind.declared),
                    number(kind.in_snapshot),
                    vec![text(if kind.ingested {
                        "yes"
                    } else {
                        "not ingested, counted only"
                    })],
                ]
            })
            .collect(),
    );
    b.paragraph(
        "Declared component types. The type filter matches exact type names; extend it with \
         the types that are not deployed units.",
    );
    b.table(
        &["Component type", "Components", "Type filter"],
        &[false, true, false],
        type_rows(&data.entities.component_types, "(no type declared)", true),
    );
    b.table(
        &["API type", "APIs"],
        &[false, true],
        type_rows(&data.entities.api_types, "(no type declared)", false),
    );
    b.table(
        &["Resource type", "Resources"],
        &[false, true],
        type_rows(&data.entities.resource_types, "(no type declared)", false),
    );

    // Dependency edges.
    let edges = &data.dependency_edges;
    b.heading(2, vec![text("Declared dependency edges")]);
    b.paragraph(&format!(
        "A dependency edge is a stored edge of class {}, from a declared relation. An edge \
         from an entity to itself is left out. Ownership and containment are attributes, \
         never dependency edges. Components of an excluded type are left out of every line \
         of this section and are listed under the type filter.",
        edges.classes.join(", ")
    ));
    b.table(
        &["Measure", "Count"],
        &[false, true],
        vec![
            vec![
                vec![text("Components in scope (type not excluded)")],
                number(edges.components_in_scope),
            ],
            vec![
                vec![text(
                    "Components with at least one outgoing dependency edge",
                )],
                share_line(&edges.with_outgoing),
            ],
            vec![
                vec![text(
                    "Components with at least one incoming dependency edge",
                )],
                share_line(&edges.with_incoming),
            ],
            vec![
                vec![text("Components with no dependency edge")],
                number(edges.components_without_edge.count),
            ],
            vec![
                vec![text("Resources with no dependency edge")],
                number(edges.resources_without_edge.count),
            ],
            vec![
                vec![text("Resources nobody depends on")],
                number(edges.resources_without_dependent.count),
            ],
        ],
    );
    b.entities(
        "Components with no dependency edge",
        &edges.components_without_edge,
    );
    b.entities(
        "Resources with no dependency edge",
        &edges.resources_without_edge,
    );
    b.entities(
        "Resources nobody depends on",
        &edges.resources_without_dependent,
    );

    // APIs.
    let apis = &data.apis;
    b.heading(2, vec![text("APIs")]);
    b.paragraph(&format!(
        "APIs in the snapshot: {}. A provider is an entity declared with providesApi toward \
         the API; a consumer is an entity declared with consumesApi or dependsOn toward it.",
        apis.count
    ));
    b.entities("APIs declared with no provider", &apis.without_provider);
    b.entities("APIs declared with no consumer", &apis.without_consumer);
    b.list(
        counted(
            "APIs declared with several providers",
            apis.with_several_providers.count,
        ),
        Some(
            "What several declared providers mean is ambiguous: the catalog does not say. \
             Every declared provider is read as required.",
        ),
        &apis.with_several_providers.apis,
        |api| {
            let mut line = titled(&api.entity_ref, api.title.as_deref());
            line.push(text(", declared providers: "));
            for (index, provider) in api.providers.iter().enumerate() {
                if index > 0 {
                    line.push(text(", "));
                }
                line.push(catalog(provider.clone()));
            }
            line
        },
    );
    b.heading(3, vec![text("API definitions")]);
    let named = |rows: &[crate::dto::coverage::NamedCount]| -> Vec<Vec<Line>> {
        rows.iter()
            .map(|row| vec![vec![catalog(row.name.clone())], number(row.count)])
            .collect()
    };
    b.table(
        &["Parse status", "APIs"],
        &[false, true],
        named(&apis.definitions.by_status),
    );
    b.table(
        &["Detected format", "APIs"],
        &[false, true],
        named(&apis.definitions.by_format),
    );
    b.list(
        counted(
            "APIs whose definition is neither parsed nor partial",
            apis.definitions.not_usable.count,
        ),
        None,
        &apis.definitions.not_usable.apis,
        |api| {
            let mut line = titled(&api.entity_ref, api.title.as_deref());
            line.push(text(", status "));
            line.push(catalog(api.status.clone()));
            line.push(text(", reason: "));
            line.push(catalog(api.reason.clone()));
            line
        },
    );

    // Relations.
    b.heading(2, vec![text("Declared relation types")]);
    b.paragraph(
        "Counted on the stored edges. A relation pair declared on both sides is one edge, \
         counted once under each of its two names. A relation toward an entity that is not \
         in the snapshot is not an edge: see the findings.",
    );
    let mut relation_rows: Vec<Vec<Line>> = data
        .relations
        .stored
        .iter()
        .map(|row| {
            vec![
                vec![catalog(row.relation_type.clone())],
                vec![catalog(row.class.clone())],
                number(row.count),
            ]
        })
        .collect();
    for organisation in &data.relations.organisation {
        relation_rows.push(vec![
            vec![catalog(organisation.clone())],
            vec![text("organisation")],
            vec![text("recognized, not stored")],
        ]);
    }
    b.table(
        &["Relation type", "Class", "Stored edges"],
        &[false, false, true],
        relation_rows,
    );
    let unknown: Vec<_> = data
        .relations
        .stored
        .iter()
        .filter(|row| row.class == "unknown")
        .collect();
    b.list(
        counted(
            "Relation types of class unknown",
            u64::try_from(unknown.len()).unwrap_or(u64::MAX),
        ),
        None,
        &unknown,
        |row| {
            vec![
                catalog(row.relation_type.clone()),
                text(format!(", stored edges: {}", row.count)),
            ]
        },
    );

    // Findings.
    b.heading(2, vec![text("Findings")]);
    b.paragraph("What the ingest recorded beside nodes and edges, by kind.");
    b.table(
        &["Finding kind", "Findings"],
        &[false, true],
        data.findings
            .iter()
            .map(|kind| vec![vec![catalog(kind.kind.clone())], number(kind.count)])
            .collect(),
    );
    for kind in data.findings.iter().filter(|kind| kind.count > 0) {
        b.list(
            vec![
                text("Findings of kind "),
                catalog(kind.kind.clone()),
                text(format!(" ({})", kind.count)),
            ],
            kind.note.as_deref(),
            &kind.findings,
            |found| {
                vec![
                    catalog(found.subject.clone()),
                    text(": "),
                    catalog(found.detail.clone()),
                ]
            },
        );
    }

    // Owner and system.
    b.heading(2, vec![text("Owner and system")]);
    b.paragraph(
        "Owner: components, APIs, resources, systems and domains. System: components, APIs \
         and resources.",
    );
    b.entities(
        "Entities that declare no owner",
        &data.attributes.without_owner,
    );
    b.entities(
        "Components, APIs and resources that declare no system",
        &data.attributes.without_system,
    );

    // Type filter.
    b.heading(2, vec![text("Type filter")]);
    b.paragraph(
        "Components of an excluded type are not analysis subjects. A configured type that \
         matches no component shows zero.",
    );
    b.table(
        &["Excluded component type", "Components excluded"],
        &[false, true],
        data.type_filter
            .iter()
            .map(|row| vec![vec![catalog(row.entity_type.clone())], number(row.count)])
            .collect(),
    );
    for row in &data.type_filter {
        b.list(
            vec![
                text("Components excluded by type "),
                catalog(row.entity_type.clone()),
                text(format!(" ({})", row.count)),
            ],
            None,
            &row.entities,
            entity_line,
        );
    }

    // Breakdown.
    breakdown(
        &mut b,
        "Every measure by owner",
        "Owner",
        "(no owner declared)",
        &data.breakdown.measures,
        &data.breakdown.by_owner,
    );
    breakdown(
        &mut b,
        "Every measure by system",
        "System",
        "(no system declared)",
        &data.breakdown.measures,
        &data.breakdown.by_system,
    );

    Document { blocks: b.blocks }
}

fn breakdown(
    b: &mut Builder,
    title: &str,
    column: &str,
    none_declared: &str,
    measures: &[Measure],
    groups: &[Group],
) {
    b.heading(2, vec![text(title)]);
    b.paragraph(&format!(
        "Each measure of this report, per declared {} ({} groups). Entities that declare \
         none form a group of their own, and so do the subjects of findings that are not \
         entities of the snapshot: with them, the counts of a measure sum to its overall \
         count. A stored edge is counted with its source, a finding with its subject. A \
         count of zero is not shown, except for a share over a denominator that is not zero.",
        column.to_lowercase(),
        groups.len()
    ));
    let mut rows = Vec::new();
    for group in groups {
        let name: Span = match (&group.membership, &group.group_ref) {
            (Membership::Declared, Some(declared)) => catalog(declared.clone()),
            (Membership::OutsideSnapshot, _) => text("(not an entity of the snapshot)"),
            _ => text(none_declared),
        };
        for measure in measures {
            let value = group.counts.get(&measure.id).copied().unwrap_or(0);
            let cell = match &measure.share_of {
                Some(denominator) => {
                    let of = group.counts.get(denominator).copied().unwrap_or(0);
                    if of == 0 {
                        continue;
                    }
                    format!("{value} of {of}")
                }
                None if value == 0 => continue,
                None => value.to_string(),
            };
            rows.push(vec![
                vec![name.clone()],
                measure_line(measure),
                vec![text(cell)],
            ]);
        }
    }
    b.table(&[column, "Measure", "Count"], &[false, false, true], rows);
}

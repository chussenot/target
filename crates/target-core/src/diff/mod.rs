//! Snapshot diff: what two snapshots hold that the other does not (spec
//! `snapshot-management`, "Snapshot diff as set arithmetic" and "Diff reports changed
//! records").
//!
//! [`compare`] is set arithmetic over two [`Content`]s, by id. It builds no projection and
//! computes no metric: it says which nodes, edges, API definition records and findings were
//! added, removed or changed, and nothing of what the difference means.
//!
//! | Record | Id | Fields that can differ |
//! |---|---|---|
//! | node | the node id | every field but the id |
//! | edge | `source class target` | `declared`, `declaredBy`, `provenance` |
//! | API definition | the node id of the API | `sha256`, `bytes`, `format`, `status`, `reason`, `operations` |
//! | finding | kind, subject and detail together | none: a finding is added or removed |
//!
//! The entity counts per kind and the schema version are compared too. With them, the diff
//! covers the whole content: it is empty exactly when the two contents are equal, which is
//! when the two snapshot ids are.
//!
//! Records are compared in canonical form, so that the order of a set-like array (tags,
//! declared relation names, operations) is never a difference.

use std::collections::{BTreeMap, BTreeSet};

use crate::TOOL_VERSION;
use crate::dto::SnapshotInfo;
use crate::dto::diff::{
    ChangedRecord, Diff, DiffReport, FindingChanges, KindCountChange, RecordChanges,
    SchemaVersionChange,
};
use crate::model::{ApiDefinition, Content, Edge, Finding, Node, Snapshot};

mod document;

#[cfg(test)]
mod tests;

pub use document::{DEFAULT_LIST_LIMIT, document};

/// The diff of two snapshots: `from` is A, `to` is B.
#[must_use]
pub fn report(from: &Snapshot, to: &Snapshot) -> DiffReport {
    let mut data = compare(&from.content, &to.content);
    data.same_snapshot = from.id == to.id;
    DiffReport {
        tool_version: TOOL_VERSION.to_owned(),
        from: SnapshotInfo::of(from),
        to: SnapshotInfo::of(to),
        data,
    }
}

/// A set, sorted and without duplicates, as the canonical form holds it.
fn as_set<T: Ord + Clone>(values: &[T]) -> BTreeSet<T> {
    values.iter().cloned().collect()
}

/// Collects the names of the fields that differ.
struct Fields(Vec<String>);

impl Fields {
    fn differs(&mut self, name: &str, differs: bool) {
        if differs {
            self.0.push(name.to_owned());
        }
    }
}

/// The names of the fields of two nodes of the same id that differ, as the snapshot writes
/// them.
fn node_fields(from: &Node, to: &Node) -> Vec<String> {
    // Every field is named: a field added to the model does not compile until it is
    // compared here.
    let Node {
        id: _,
        kind,
        entity_type,
        name,
        namespace,
        title,
        owner,
        system,
        domain,
        lifecycle,
        tags,
        source,
    } = from;
    let mut fields = Fields(Vec::new());
    fields.differs("kind", *kind != to.kind);
    fields.differs("type", *entity_type != to.entity_type);
    fields.differs("name", *name != to.name);
    fields.differs("namespace", *namespace != to.namespace);
    fields.differs("title", *title != to.title);
    fields.differs("owner", *owner != to.owner);
    fields.differs("system", *system != to.system);
    fields.differs("domain", *domain != to.domain);
    fields.differs("lifecycle", *lifecycle != to.lifecycle);
    fields.differs("tags", as_set(tags) != as_set(&to.tags));
    fields.differs("source", *source != to.source);
    fields.0
}

/// The names of the fields of two edges of the same id that differ.
fn edge_fields(from: &Edge, to: &Edge) -> Vec<String> {
    let Edge {
        id: _,
        source,
        target,
        class,
        declared,
        declared_by,
        provenance,
    } = from;
    let mut fields = Fields(Vec::new());
    // The id holds the three: they differ only in a content that is not canonical.
    fields.differs("source", *source != to.source);
    fields.differs("target", *target != to.target);
    fields.differs("class", *class != to.class);
    fields.differs("declared", as_set(declared) != as_set(&to.declared));
    fields.differs("declaredBy", *declared_by != to.declared_by);
    fields.differs("provenance", *provenance != to.provenance);
    fields.0
}

/// The names of the fields of the definition records of one API that differ.
fn definition_fields(from: &ApiDefinition, to: &ApiDefinition) -> Vec<String> {
    let ApiDefinition {
        sha256,
        bytes,
        format,
        status,
        reason,
        operations,
    } = from;
    let mut fields = Fields(Vec::new());
    fields.differs("sha256", *sha256 != to.sha256);
    fields.differs("bytes", *bytes != to.bytes);
    fields.differs("format", *format != to.format);
    fields.differs("status", *status != to.status);
    fields.differs("reason", *reason != to.reason);
    fields.differs("operations", as_set(operations) != as_set(&to.operations));
    fields.0
}

/// The set arithmetic of one sort of record, both sides keyed by id.
fn records<T>(
    from: &BTreeMap<&str, &T>,
    to: &BTreeMap<&str, &T>,
    fields: impl Fn(&T, &T) -> Vec<String>,
) -> RecordChanges {
    let mut changes = RecordChanges::default();
    for (&id, &before) in from {
        match to.get(id) {
            None => changes.removed.push(id.to_owned()),
            Some(&after) => {
                let fields = fields(before, after);
                if !fields.is_empty() {
                    changes.changed.push(ChangedRecord {
                        id: id.to_owned(),
                        fields,
                    });
                }
            }
        }
    }
    changes.added = to
        .keys()
        .filter(|id| !from.contains_key(*id))
        .map(|&id| id.to_owned())
        .collect();
    changes
}

/// What `to` holds that `from` does not, and the reverse, by id. `same_snapshot` is left
/// false: two contents carry no id, and [`report`] sets it from the snapshots.
///
/// A content that holds an id twice is not a valid model; the last record of the id is the
/// one compared.
#[must_use]
pub fn compare(from: &Content, to: &Content) -> Diff {
    fn nodes(content: &Content) -> BTreeMap<&str, &Node> {
        content
            .nodes
            .iter()
            .map(|node| (node.id.as_str(), node))
            .collect()
    }
    fn edges(content: &Content) -> BTreeMap<&str, &Edge> {
        content
            .edges
            .iter()
            .map(|edge| (edge.id.as_str(), edge))
            .collect()
    }
    fn definitions(content: &Content) -> BTreeMap<&str, &ApiDefinition> {
        content
            .definitions
            .iter()
            .map(|(id, definition)| (id.as_str(), definition))
            .collect()
    }

    let findings_from: BTreeSet<&Finding> = from.findings.iter().collect();
    let findings_to: BTreeSet<&Finding> = to.findings.iter().collect();

    let kinds: BTreeSet<&String> = from
        .kind_counts
        .keys()
        .chain(to.kind_counts.keys())
        .collect();
    let kind_counts = kinds
        .into_iter()
        .filter_map(|kind| {
            let before = from.kind_counts.get(kind).copied().unwrap_or(0);
            let after = to.kind_counts.get(kind).copied().unwrap_or(0);
            (before != after).then(|| KindCountChange {
                kind: kind.clone(),
                from: before,
                to: after,
            })
        })
        .collect();

    Diff {
        same_snapshot: false,
        schema_version: (from.schema_version != to.schema_version).then_some(SchemaVersionChange {
            from: from.schema_version,
            to: to.schema_version,
        }),
        nodes: records(&nodes(from), &nodes(to), node_fields),
        edges: records(&edges(from), &edges(to), edge_fields),
        definitions: records(&definitions(from), &definitions(to), definition_fields),
        findings: FindingChanges {
            added: findings_to
                .difference(&findings_from)
                .map(|&finding| finding.clone())
                .collect(),
            removed: findings_from
                .difference(&findings_to)
                .map(|&finding| finding.clone())
                .collect(),
        },
        kind_counts,
    }
}

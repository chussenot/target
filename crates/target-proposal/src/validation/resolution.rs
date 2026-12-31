//! The facts about the world, and whether the values and the `resolution` section agree.

use std::collections::BTreeMap;

use super::Judged;
use crate::contract::{Proposal, ResolutionEntry, Source, WorkloadKind};
use crate::read::{Problem, Reason, shown};

/// A rule that reads a fact from an annotation of the catalog entity
/// (`docs/explanation/decisions/0024-workload-hints-from-raw.md`).
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum Rule {
    /// The label selector, as written.
    LabelSelector,
    /// The label selector Backstage makes from its id annotation.
    Id,
    /// The namespace, as written.
    Namespace,
}

impl Rule {
    /// The id of the rule, as an entry of `resolution` names it.
    #[must_use]
    pub const fn id(self) -> &'static str {
        match self {
            Self::LabelSelector => "backstage-kubernetes/label-selector",
            Self::Id => "backstage-kubernetes/id",
            Self::Namespace => "backstage-kubernetes/namespace",
        }
    }

    /// The key of the annotation the rule reads.
    #[must_use]
    pub const fn annotation(self) -> &'static str {
        match self {
            Self::LabelSelector => "backstage.io/kubernetes-label-selector",
            Self::Id => "backstage.io/kubernetes-id",
            Self::Namespace => "backstage.io/kubernetes-namespace",
        }
    }

    /// The value the rule gives for the text of its annotation. An empty text counts as no
    /// annotation.
    #[must_use]
    pub fn value(self, text: &str) -> Option<String> {
        if text.is_empty() {
            return None;
        }
        Some(match self {
            Self::LabelSelector | Self::Namespace => text.to_owned(),
            Self::Id => format!("{}={text}", self.annotation()),
        })
    }
}

/// One fact of a document: what the environment, the namespace, the workload kind, the
/// selector, the service account and the URL of each probe have in common.
struct Fact<'a> {
    path: String,
    value: Option<&'a str>,
    /// The rules that can declare it. None for a fact no catalog holds.
    rules: &'static [Rule],
}

/// The facts of a document, in the order of the contract.
fn facts(proposal: &Proposal) -> Vec<Fact<'_>> {
    let workload = &proposal.workload;
    let fact = |name: &str, value, rules| Fact {
        path: format!("workload.{name}"),
        value,
        rules,
    };
    let mut facts = vec![
        fact("environment", workload.environment.as_deref(), &[]),
        fact(
            "namespace",
            workload.namespace.as_deref(),
            &[Rule::Namespace],
        ),
        fact("kind", workload.kind.map(kind_name), &[]),
        fact(
            "selector",
            workload.selector.as_deref(),
            &[Rule::LabelSelector, Rule::Id],
        ),
        fact("serviceAccount", workload.service_account.as_deref(), &[]),
    ];
    for (index, probe) in proposal.validation.probes.iter().enumerate() {
        facts.push(Fact {
            path: format!("validation.probes[{index}].url"),
            value: probe.url.as_deref(),
            rules: &[],
        });
    }
    facts
}

const fn kind_name(kind: WorkloadKind) -> &'static str {
    match kind {
        WorkloadKind::Deployment => "deployment",
        WorkloadKind::StatefulSet => "statefulset",
        WorkloadKind::DaemonSet => "daemonset",
    }
}

/// The entries of a document by the path they name.
fn entries_by_field(proposal: &Proposal) -> BTreeMap<&str, Vec<&ResolutionEntry>> {
    let mut entries: BTreeMap<&str, Vec<&ResolutionEntry>> = BTreeMap::new();
    for entry in &proposal.resolution {
        entries.entry(&entry.field).or_default().push(entry);
    }
    entries
}

/// Where the values and their entries disagree: at most one reason for each fact, in the
/// order of the contract, then one for each entry that names no fact.
pub(super) fn inconsistencies(proposal: &Proposal, reasons: &mut Judged<'_>) {
    if reasons.is_done() {
        return;
    }
    let mut entries = entries_by_field(proposal);
    for fact in &facts(proposal) {
        let problem = match entries.remove(fact.path.as_str()).as_deref() {
            None => Some(Problem::NoEntry),
            Some([entry]) => disagreement(fact, entry),
            Some(_) => Some(Problem::SeveralEntries),
        };
        if let Some(problem) = problem {
            reasons.add(&fact.path, problem);
        }
    }
    // What is left in `entries` names no fact.
    for (index, entry) in proposal.resolution.iter().enumerate() {
        if reasons.is_done() {
            return;
        }
        if entries.contains_key(entry.field.as_str()) {
            let found = shown(&entry.field);
            reasons.add(
                format!("resolution[{index}].field"),
                Problem::NotAFact { found },
            );
        }
    }
}

fn disagreement(fact: &Fact<'_>, entry: &ResolutionEntry) -> Option<Problem> {
    let source = entry.source;
    match (source, fact.value) {
        (Source::Inferred | Source::Missing, Some(_)) => Some(Problem::ValueUnder(source)),
        (Source::Declared | Source::Supplied, None) => Some(Problem::NoValueUnder(source)),
        (Source::Declared, Some(value)) => {
            not_following(value, fact.rules, entry).map(|why| Problem::NotFollowing { why })
        }
        (Source::Supplied, Some(_)) | (Source::Inferred | Source::Missing, None) => None,
    }
}

/// Why a declared value does not follow from the rule and the evidence of its entry. The
/// value and the text of the annotation are not quoted.
fn not_following(value: &str, rules: &[Rule], entry: &ResolutionEntry) -> Option<&'static str> {
    if rules.is_empty() {
        return Some("no rule reads this field from the catalog");
    }
    let Some(rule) = rules
        .iter()
        .find(|rule| entry.rule.as_deref() == Some(rule.id()))
    else {
        return Some("its entry names no rule that declares this field");
    };
    let text = entry
        .evidence
        .as_ref()
        .and_then(|evidence| evidence.annotation.as_ref())
        .filter(|annotation| annotation.key == rule.annotation())
        .map(|annotation| annotation.text.as_str());
    let Some(text) = text else {
        return Some("its entry does not hold the annotation its rule reads");
    };
    (rule.value(text).as_deref() != Some(value))
        .then_some("its rule gives another value for the text of the annotation")
}

/// The facts nobody declared or supplied, of a document whose values and entries agree.
pub(super) fn unresolved(proposal: &Proposal) -> Vec<Reason> {
    let entries = entries_by_field(proposal);
    let mut reasons = Vec::new();
    for fact in facts(proposal) {
        for entry in entries.get(fact.path.as_str()).into_iter().flatten() {
            if matches!(entry.source, Source::Inferred | Source::Missing) {
                reasons.push(Reason {
                    field: fact.path.clone(),
                    problem: Problem::Unresolved(entry.source),
                });
            }
        }
    }
    reasons
}

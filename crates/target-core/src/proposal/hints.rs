//! What the catalog says of the workload of an entity: its Kubernetes annotations, read from
//! `raw` of the snapshot by a fixed table and by nothing else
//! (`docs/explanation/decisions/0024-workload-hints-from-raw.md`).
//!
//! | Fact | Read from | Source | Rule |
//! |---|---|---|---|
//! | selector | the label selector annotation, else the id annotation | `declared` | [`HintRule`] |
//! | selector | neither: the entity name, as a suggestion | `inferred` | [`RULE_ENTITY_NAME`] |
//! | namespace | the namespace annotation | `declared` | [`HintRule`] |
//! | environment | nothing: a cluster annotation is kept as evidence | `missing` | [`RULE_CLUSTER`] |
//! | workload kind, service account | nothing | `missing` | |
//!
//! An empty annotation counts as absent, and so does one that is not text. A selector that
//! Kubernetes cannot read is `missing`, with the text and the reason. A guess is never among
//! the values.
//!
//! `raw` is outside the id of the snapshot: a hint is as old as the first ingest of the
//! content, and a snapshot made from a canonical graph file has none.

use serde_json::Value;
use target_proposal::label_selector::{is_label_selector, is_one_equality};
use target_proposal::{
    Annotation, HintRule, ResolutionEntry, ResolutionEvidence, Source, Workload,
};

use crate::model::Snapshot;

/// The rule that suggests a selector from the entity name, as the Backstage backend does.
pub const RULE_ENTITY_NAME: &str = "backstage-kubernetes/entity-name";

/// The rule that keeps the cluster annotation as evidence and declares no environment.
pub const RULE_CLUSTER: &str = "backstage-kubernetes/cluster-not-environment";

/// The annotation [`RULE_CLUSTER`] reads.
const CLUSTER_ANNOTATION: &str = "backstage.io/kubernetes-cluster";

const NO_ENTITY: &str = "The snapshot holds no catalog entity to read an annotation from.";

/// The workload section of a draft and the entry of each of its facts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct WorkloadHints {
    /// The facts the catalog declares. The others are absent.
    pub workload: Workload,
    /// One entry for each fact of the workload, in the order of the contract.
    pub resolution: Vec<ResolutionEntry>,
}

impl WorkloadHints {
    /// Whether an annotation declares the selector.
    #[must_use]
    pub const fn declares_selector(&self) -> bool {
        self.workload.selector.is_some()
    }
}

/// The catalog entity of a node, as far as the rules read it.
struct RawEntity {
    name: String,
    annotations: Value,
}

impl RawEntity {
    fn read(snapshot: &Snapshot, entity_ref: &str) -> Option<Self> {
        // The text of a raw entity was checked to be JSON when the snapshot was made or read.
        let mut entity = snapshot.raw.get(entity_ref)?.to_value().ok()?;
        let metadata = entity.get_mut("metadata")?;
        Some(Self {
            name: metadata.get("name")?.as_str()?.to_owned(),
            annotations: metadata
                .get_mut("annotations")
                .map_or(Value::Null, Value::take),
        })
    }

    /// The text of an annotation, unless it is empty.
    fn annotation(&self, key: &str) -> Option<&str> {
        self.annotations
            .get(key)?
            .as_str()
            .filter(|text| !text.is_empty())
    }
}

/// A value, when there is one, and what its entry says.
struct Fact {
    value: Option<String>,
    source: Source,
    rule: Option<&'static str>,
    annotation: Option<Annotation>,
    reasoning: Vec<String>,
    suggestion: Option<String>,
}

impl Fact {
    fn missing(reason: impl Into<String>) -> Self {
        Self {
            value: None,
            source: Source::Missing,
            rule: None,
            annotation: None,
            reasoning: vec![reason.into()],
            suggestion: None,
        }
    }

    /// What `rule` gives for the text of its annotation.
    fn declared(rule: HintRule, text: &str) -> Self {
        Self {
            value: rule.value(text),
            source: Source::Declared,
            rule: Some(rule.id()),
            annotation: Some(annotation(rule.annotation(), text)),
            reasoning: Vec::new(),
            suggestion: None,
        }
    }

    fn entry(self, field: &str) -> (Option<String>, ResolutionEntry) {
        let evidence = ResolutionEvidence {
            annotation: self.annotation,
            reasoning: self.reasoning,
            path_candidates: Vec::new(),
        };
        let entry = ResolutionEntry {
            field: format!("workload.{field}"),
            source: self.source,
            rule: self.rule.map(str::to_owned),
            evidence: (evidence != ResolutionEvidence::default()).then_some(evidence),
            suggestion: self.suggestion,
        };
        (self.value, entry)
    }
}

fn annotation(key: &str, text: &str) -> Annotation {
    Annotation {
        key: key.to_owned(),
        text: text.to_owned(),
    }
}

/// What the catalog entity of the node `entity_ref` declares of its workload.
#[must_use]
pub fn workload_hints(snapshot: &Snapshot, entity_ref: &str) -> WorkloadHints {
    let entity = RawEntity::read(snapshot, entity_ref);
    let entity = entity.as_ref();
    let (_, environment) = environment(entity).entry("environment");
    let (namespace, namespace_entry) = namespace(entity).entry("namespace");
    let (_, kind) =
        Fact::missing("The catalog does not say which kind of workload runs the entity.")
            .entry("kind");
    let (selector, selector_entry) = selector(entity).entry("selector");
    let (_, service_account) =
        Fact::missing("A service account is never in the catalog.").entry("serviceAccount");
    WorkloadHints {
        workload: Workload {
            environment: None,
            namespace,
            kind: None,
            selector,
            service_account: None,
        },
        resolution: vec![
            environment,
            namespace_entry,
            kind,
            selector_entry,
            service_account,
        ],
    }
}

fn environment(entity: Option<&RawEntity>) -> Fact {
    let cluster = entity.and_then(|entity| entity.annotation(CLUSTER_ANNOTATION));
    match cluster {
        None => Fact::missing("An environment is never in the catalog."),
        Some(cluster) => Fact {
            rule: Some(RULE_CLUSTER),
            annotation: Some(annotation(CLUSTER_ANNOTATION, cluster)),
            ..Fact::missing(
                "The annotation names a cluster of the configuration of Backstage, which is not \
                 an environment.",
            )
        },
    }
}

fn namespace(entity: Option<&RawEntity>) -> Fact {
    let Some(entity) = entity else {
        return Fact::missing(NO_ENTITY);
    };
    let rule = HintRule::Namespace;
    entity.annotation(rule.annotation()).map_or_else(
        || Fact::missing("The entity declares no namespace, and none is guessed."),
        |text| Fact::declared(rule, text),
    )
}

fn selector(entity: Option<&RawEntity>) -> Fact {
    let Some(entity) = entity else {
        return Fact::missing(NO_ENTITY);
    };
    let declared = |rule: HintRule| {
        entity
            .annotation(rule.annotation())
            .map(|text| Fact::declared(rule, text))
    };
    let id = declared(HintRule::Id);
    let Some(selector) = declared(HintRule::LabelSelector) else {
        return id.map_or_else(|| from_the_name(&entity.name), judged);
    };
    let mut fact = judged(selector);
    if id.is_some() {
        fact.reasoning.push(format!(
            "The entity also declares an id: the annotation `{}` is ignored, as Backstage does.",
            HintRule::Id.annotation()
        ));
    }
    fact
}

/// A declared selector, held to what Kubernetes and the Litmus export read.
fn judged(mut fact: Fact) -> Fact {
    let value = fact.value.as_deref().unwrap_or_default();
    if !is_label_selector(value) {
        fact.value = None;
        fact.source = Source::Missing;
        fact.reasoning.push(
            "The text of the annotation does not give a selector: it is not a valid label \
             selector, or no label can hold it."
                .to_owned(),
        );
    } else if !is_one_equality(value) {
        fact.reasoning.push(
            "The Litmus export takes one equality requirement only, `key=value`: it refuses \
             this selector."
                .to_owned(),
        );
    }
    fact
}

/// The selector the Backstage backend looks for when nothing is declared: a suggestion.
fn from_the_name(name: &str) -> Fact {
    Fact {
        value: None,
        source: Source::Inferred,
        rule: Some(RULE_ENTITY_NAME),
        annotation: None,
        reasoning: vec![
            "The entity declares no selector and no id. Backstage then looks for the entity \
             name."
                .to_owned(),
        ],
        suggestion: HintRule::Id.value(name),
    }
}

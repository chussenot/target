//! Question 11: a miniature of the contract, with every serde shape the real one will use,
//! and its JSON Schema generated two ways from the same types.
//!
//! - schemars =1.2.3, `schema_for!`
//! - utoipa =6.0.0, the derive the workspace already uses for the OpenAPI document

use std::collections::BTreeMap;

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use utoipa::ToSchema;

/// A proposal, in miniature.
#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Proposal {
    pub api_version: ApiVersion,
    pub kind: Kind,
    /// Stable across snapshots, usable in a Kubernetes resource name.
    #[schemars(pattern(r"^[a-z0-9]([a-z0-9-]{0,38}[a-z0-9])?$"))]
    #[schema(pattern = r"^[a-z0-9]([a-z0-9-]{0,38}[a-z0-9])?$")]
    pub id: String,
    pub title: String,
    /// Optional: absent, never null, when written.
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub owner: Option<String>,
    pub hypothesis: HypothesisKind,
    pub fault: Fault,
    pub probes: Vec<Probe>,
    /// For each field the export needs: its source.
    pub resolution: BTreeMap<String, Resolution>,
}

#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, ToSchema)]
pub enum ApiVersion {
    #[serde(rename = "target.example/v1alpha1")]
    V1Alpha1,
}

#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, ToSchema)]
pub enum Kind {
    ResilienceExperimentProposal,
}

/// A plain enum.
#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum HypothesisKind {
    /// The target keeps answering while one of its pods is deleted.
    Redundancy,
    /// Documented, not built.
    DependentTolerance,
}

/// A tagged union with one variant today: the fault model.
///
/// The field names are renamed variant by variant: utoipa 6.0.0 ignores
/// `rename_all_fields` (see [`traps::FaultRenamedAtOnce`]).
#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, ToSchema)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Fault {
    #[serde(rename_all = "camelCase")]
    PodDelete { scope: Scope, duration_seconds: u32, interval_seconds: u32, force: bool },
}

/// A tagged union with a variant that holds nothing and one that holds a field.
///
/// `OnePod {}` and not `OnePod`: serde lets unknown fields through a unit variant of an
/// internally tagged enum, `deny_unknown_fields` or not (see [`traps::ScopeWithUnit`]).
#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, ToSchema)]
#[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
pub enum Scope {
    OnePod {},
    Percent { percent: u8 },
}

/// The two shapes the contract must not use, kept to show what they do.
pub mod traps {
    use super::{Deserialize, JsonSchema, Serialize, ToSchema};

    #[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, ToSchema)]
    #[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
    pub enum ScopeWithUnit {
        OnePod,
        Percent { percent: u8 },
    }

    /// Can utoipa be told, variant by variant, what it does not read from the enum?
    #[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, ToSchema)]
    #[serde(tag = "kind", rename_all = "kebab-case", deny_unknown_fields)]
    pub enum ScopeVariantDenies {
        // `#[schema(additional_properties = false)]` here does not compile on utoipa 6.0.0:
        // "unexpected attribute: additional_properties, expected any of: example, examples,
        // default, xml, title, rename, rename_all, deprecated, max_properties,
        // min_properties, no_recursion". Nor does serde take `deny_unknown_fields` on a variant.
        Percent {
            #[schema(maximum = 100)]
            percent: u8,
        },
    }

    #[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, ToSchema)]
    #[serde(tag = "kind", rename_all = "kebab-case", rename_all_fields = "camelCase", deny_unknown_fields)]
    pub enum FaultRenamedAtOnce {
        PodDelete { duration_seconds: u32 },
    }
}

#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Probe {
    /// The entity the probe observes.
    pub observes: String,
    pub url: String,
    pub expected_status: u16,
}

#[derive(Debug, PartialEq, Serialize, Deserialize, JsonSchema, ToSchema)]
#[serde(rename_all = "camelCase", deny_unknown_fields)]
pub struct Resolution {
    pub source: Source,
    #[serde(default, skip_serializing_if = "Option::is_none")]
    pub evidence: Option<String>,
}

#[derive(Debug, Clone, Copy, PartialEq, Serialize, Deserialize, JsonSchema, ToSchema)]
#[serde(rename_all = "kebab-case")]
pub enum Source {
    Declared,
    Supplied,
    Inferred,
    Missing,
}

/// The identifier of the schema document. A placeholder: the API group is an ADR's to choose.
pub const SCHEMA_ID: &str = "https://target.example/schemas/proposal.v1alpha1.schema.json";

fn pretty(value: &Value) -> String {
    // A tree of strings, numbers and maps with string keys: nothing to fail on.
    let mut text = serde_json::to_string_pretty(value).unwrap_or_default();
    text.push('\n');
    text
}

/// The schema schemars generates: draft 2020-12, definitions under `$defs`.
#[must_use]
pub fn schemars_schema() -> String {
    let mut schema = serde_json::to_value(schemars::schema_for!(Proposal)).unwrap_or_default();
    schema["$id"] = json!(SCHEMA_ID);
    pretty(&schema)
}

/// The schema utoipa generates, lifted out of an OpenAPI document: the component schemas
/// become `$defs`, and every `#/components/schemas/` reference is rewritten to match.
/// OpenAPI 3.1 schemas are JSON Schema 2020-12, which is what makes this legitimate.
#[must_use]
pub fn utoipa_schema() -> String {
    let mut referenced = Vec::new();
    <Proposal as ToSchema>::schemas(&mut referenced);
    let mut defs: BTreeMap<String, Value> = referenced
        .into_iter()
        .map(|(name, schema)| (name, serde_json::to_value(schema).unwrap_or_default()))
        .collect();
    let mut root = serde_json::to_value(<Proposal as utoipa::PartialSchema>::schema()).unwrap_or_default();
    defs.values_mut().for_each(rewrite_refs);
    rewrite_refs(&mut root);
    let Value::Object(members) = &mut root else { return String::new() };
    members.insert("$schema".to_owned(), json!("https://json-schema.org/draft/2020-12/schema"));
    members.insert("$id".to_owned(), json!(SCHEMA_ID));
    members.insert("title".to_owned(), json!("Proposal"));
    members.insert("$defs".to_owned(), json!(defs));
    pretty(&root)
}

fn rewrite_refs(value: &mut Value) {
    match value {
        Value::Object(members) => {
            if let Some(Value::String(reference)) = members.get_mut("$ref") {
                if let Some(name) = reference.strip_prefix("#/components/schemas/") {
                    *reference = format!("#/$defs/{name}");
                }
            }
            members.values_mut().for_each(rewrite_refs);
        }
        Value::Array(items) => items.iter_mut().for_each(rewrite_refs),
        _ => {}
    }
}

/// A valid document.
#[must_use]
pub fn valid() -> Value {
    json!({
        "apiVersion": "target.example/v1alpha1",
        "kind": "ResilienceExperimentProposal",
        "id": "checkout-7c2a",
        "title": "Redundancy of checkout",
        "owner": "group:default/shop",
        "hypothesis": "redundancy",
        "fault": {
            "kind": "pod-delete",
            "scope": {"kind": "percent", "percent": 50},
            "durationSeconds": 30,
            "intervalSeconds": 10,
            "force": false
        },
        "probes": [{"observes": "component:default/checkout", "url": "http://checkout.shop.svc:8080/healthz", "expectedStatus": 200}],
        "resolution": {
            "target.namespace": {"source": "declared", "evidence": "backstage.io/kubernetes-namespace"},
            "target.environment": {"source": "supplied"}
        }
    })
}

/// Documents, each one change away from [`valid`], with a name saying what changed.
#[must_use]
pub fn instances() -> Vec<(&'static str, Value)> {
    let with = |pointer: &str, value: Value| {
        let mut document = valid();
        let (parent, key) = pointer.rsplit_once('/').unwrap_or(("", pointer));
        if let Some(Value::Object(members)) = document.pointer_mut(parent) {
            members.insert(key.to_owned(), value);
        }
        document
    };
    let without = |pointer: &str| {
        let mut document = valid();
        let (parent, key) = pointer.rsplit_once('/').unwrap_or(("", pointer));
        if let Some(Value::Object(members)) = document.pointer_mut(parent) {
            members.remove(key);
        }
        document
    };
    vec![
        ("valid", valid()),
        ("optional field absent", without("/owner")),
        ("optional field null", with("/owner", Value::Null)),
        ("one-pod scope (empty variant)", with("/fault/scope", json!({"kind": "one-pod"}))),
        ("unknown field, top level", with("/status", json!("approved"))),
        ("unknown field, nested struct", with("/probes/0/headers", json!({}))),
        ("unknown field, tagged variant", with("/fault/gracePeriod", json!(5))),
        ("unknown field, empty variant", with("/fault/scope", json!({"kind": "one-pod", "percent": 5}))),
        ("unknown field, map value", with("/resolution/target.environment/by", json!("me"))),
        ("unknown enum value", with("/hypothesis", json!("latency"))),
        ("unknown tag", with("/fault/kind", json!("network-latency"))),
        ("tag absent", without("/fault/kind")),
        ("wrong constant apiVersion", with("/apiVersion", json!("target.example/v2"))),
        ("required field absent", without("/title")),
        ("string where integer", with("/fault/durationSeconds", json!("30"))),
        ("negative where unsigned", with("/fault/durationSeconds", json!(-1))),
        ("float where integer", with("/fault/durationSeconds", json!(1.5))),
        ("u8 out of range", with("/fault/scope/percent", json!(300))),
        ("u32 out of range", with("/fault/durationSeconds", json!(4_294_967_296_u64))),
        ("integer where string", with("/title", json!(30))),
        ("id off its pattern (schema-only rule)", with("/id", json!("Checkout_7C2A"))),
    ]
}

//! Minimal lenient operation extractor (spike, disposable).
use serde::de::{Deserialize, Deserializer, IgnoredAny, MapAccess, SeqAccess, Visitor};
use std::collections::BTreeMap;
use std::fmt;
use std::marker::PhantomData;

/// A map if the input is a map; `None`/`scalar` otherwise. Never a type error.
pub struct Lax<T> {
    pub map: Option<BTreeMap<String, T>>,
    pub scalar: Option<String>,
}
impl<T> Default for Lax<T> {
    fn default() -> Self {
        Lax { map: None, scalar: None }
    }
}
impl<'de, T: Deserialize<'de>> Deserialize<'de> for Lax<T> {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        struct V<T>(PhantomData<T>);
        impl<'de, T: Deserialize<'de>> Visitor<'de> for V<T> {
            type Value = Lax<T>;
            fn expecting(&self, f: &mut fmt::Formatter) -> fmt::Result {
                f.write_str("any")
            }
            fn visit_map<A: MapAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
                let mut m = BTreeMap::new();
                while let Some(k) = a.next_key::<String>()? {
                    m.insert(k, a.next_value::<T>()?);
                }
                Ok(Lax { map: Some(m), scalar: None })
            }
            fn visit_seq<A: SeqAccess<'de>>(self, mut a: A) -> Result<Self::Value, A::Error> {
                while a.next_element::<IgnoredAny>()?.is_some() {}
                Ok(Lax::default())
            }
            fn visit_str<E>(self, s: &str) -> Result<Self::Value, E> {
                Ok(Lax { map: None, scalar: Some(s.chars().take(256).collect()) })
            }
            fn visit_bool<E>(self, v: bool) -> Result<Self::Value, E> {
                Ok(Lax { map: None, scalar: Some(v.to_string()) })
            }
            fn visit_i64<E>(self, v: i64) -> Result<Self::Value, E> {
                Ok(Lax { map: None, scalar: Some(v.to_string()) })
            }
            fn visit_u64<E>(self, v: u64) -> Result<Self::Value, E> {
                Ok(Lax { map: None, scalar: Some(v.to_string()) })
            }
            fn visit_f64<E>(self, v: f64) -> Result<Self::Value, E> {
                Ok(Lax { map: None, scalar: Some(format!("{v:.1}")) })
            }
            fn visit_unit<E>(self) -> Result<Self::Value, E> {
                Ok(Lax::default())
            }
            fn visit_none<E>(self) -> Result<Self::Value, E> {
                Ok(Lax::default())
            }
        }
        d.deserialize_any(V(PhantomData))
    }
}

/// An object of which only `$ref`, `action`, `address`, `channel`, `publish`,
/// `subscribe`, `additionalOperations` and the key names matter.
#[derive(Default)]
pub struct Item {
    keys: Vec<String>,
    reference: Option<String>,
    action: Option<String>,
    address: Option<String>,
    channel_ref: Option<String>,
    extra_methods: Vec<String>,
}
impl<'de> Deserialize<'de> for Item {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        let raw: Lax<Field> = Lax::deserialize(d)?;
        let mut it = Item::default();
        for (k, v) in raw.map.unwrap_or_default() {
            match k.as_str() {
                "$ref" => it.reference = v.0.scalar,
                "action" => it.action = v.0.scalar,
                "address" => it.address = v.0.scalar,
                "channel" => it.channel_ref = v.0.map.and_then(|mut m| m.remove("$ref")).and_then(|s| s.0),
                "additionalOperations" => it.extra_methods = v.0.map.map(|m| m.into_keys().collect()).unwrap_or_default(),
                _ => {}
            }
            it.keys.push(k);
        }
        Ok(it)
    }
}
struct Field(Lax<Scalar>);
impl<'de> Deserialize<'de> for Field {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Lax::deserialize(d).map(Field)
    }
}
struct Scalar(Option<String>);
impl<'de> Deserialize<'de> for Scalar {
    fn deserialize<D: Deserializer<'de>>(d: D) -> Result<Self, D::Error> {
        Lax::<IgnoredAny>::deserialize(d).map(|l| Scalar(l.scalar))
    }
}

#[derive(serde::Deserialize, Default)]
pub struct Doc {
    #[serde(default)]
    openapi: Lax<IgnoredAny>,
    #[serde(default)]
    swagger: Lax<IgnoredAny>,
    #[serde(default)]
    asyncapi: Lax<IgnoredAny>,
    #[serde(default)]
    paths: Lax<Item>,
    #[serde(default)]
    webhooks: Lax<Item>,
    #[serde(default)]
    channels: Lax<Item>,
    #[serde(default)]
    operations: Lax<Item>,
    #[serde(default, rename = "$text")]
    text: Option<IgnoredAny>,
    #[serde(default, rename = "$json")]
    json: Option<IgnoredAny>,
    #[serde(default, rename = "$yaml")]
    yaml: Option<IgnoredAny>,
    #[serde(default, rename = "$openapi")]
    oa: Option<IgnoredAny>,
    #[serde(default, rename = "$asyncapi")]
    aa: Option<IgnoredAny>,
}

const METHODS: [&str; 9] = ["get", "put", "post", "delete", "options", "head", "patch", "trace", "query"];

#[derive(Debug)]
pub struct Out {
    pub format: String,
    pub status: &'static str,
    pub ops: Vec<String>,
}
fn out(format: impl Into<String>, mut ops: Vec<String>, unresolved: usize) -> Out {
    ops.sort();
    let status = if unresolved > 0 {
        "partial"
    } else if ops.is_empty() {
        "no-operations"
    } else {
        "parsed"
    };
    Out { format: format.into(), status, ops }
}

fn pointer_tail(r: &str, prefix: &str) -> Option<String> {
    r.strip_prefix(prefix).map(|s| s.replace("~1", "/").replace("~0", "~"))
}

pub fn walk(doc: Doc) -> Out {
    let mut ops = Vec::new();
    let mut unresolved = 0;
    if doc.text.is_some() || doc.json.is_some() || doc.yaml.is_some() || doc.oa.is_some() || doc.aa.is_some() {
        return Out { format: "placeholder".into(), status: "unresolved-placeholder", ops };
    }
    let openapi = doc.openapi.scalar.or(doc.swagger.scalar);
    if let Some(v) = openapi {
        unresolved += usize::from(doc.paths.scalar.is_some());
        for (prefix, map) in [("", doc.paths), ("webhook ", doc.webhooks)] {
            for (path, item) in map.map.unwrap_or_default() {
                if path.starts_with("x-") {
                    continue;
                }
                if item.reference.is_some() || item.keys.iter().any(|k| matches!(k.as_str(), "$text" | "$json" | "$yaml")) {
                    unresolved += 1;
                }
                for k in item.keys.iter().filter(|k| METHODS.contains(&k.as_str())) {
                    ops.push(format!("{prefix}{} {path}", k.to_uppercase()));
                }
                for m in &item.extra_methods {
                    ops.push(format!("{prefix}{m} {path}"));
                }
            }
        }
        return out(format!("openapi-{v}"), ops, unresolved);
    }
    let Some(v) = doc.asyncapi.scalar else {
        return Out { format: "unknown".into(), status: "unsupported-format", ops };
    };
    let channels = doc.channels.map.unwrap_or_default();
    if v.starts_with("2.") {
        for (name, ch) in &channels {
            if ch.reference.is_some() {
                unresolved += 1;
            }
            // 2.x keywords are from the client's side; report the application's action.
            for (kw, action) in [("publish", "receive"), ("subscribe", "send")] {
                if ch.keys.iter().any(|k| k == kw) {
                    ops.push(format!("{action} {name}"));
                }
            }
        }
    } else if v.starts_with("3.") {
        for (_, op) in doc.operations.map.unwrap_or_default() {
            let channel = op.channel_ref.as_deref().and_then(|r| pointer_tail(r, "#/channels/"));
            match (op.action, channel) {
                (Some(a), Some(c)) => {
                    let addr = channels.get(&c).and_then(|c| c.address.clone()).unwrap_or(c);
                    ops.push(format!("{a} {addr}"));
                }
                _ => unresolved += 1,
            }
        }
    } else {
        return Out { format: format!("asyncapi-{v}"), status: "unsupported-format", ops };
    }
    out(format!("asyncapi-{v}"), ops, unresolved)
}

pub fn proto(src: &str) -> Result<Out, String> {
    let fd = protox_parse::parse("definition.proto", src).map_err(|e| e.to_string())?;
    let pkg = fd.package.clone().unwrap_or_default();
    let mut ops = Vec::new();
    for s in &fd.service {
        for m in &s.method {
            ops.push(format!("{pkg}.{}/{}", s.name(), m.name()));
        }
    }
    Ok(out("protobuf", ops, 0))
}

pub fn graphql_apollo(src: &str) -> Result<Out, String> {
    use apollo_parser::cst::{self, CstNode};
    let tree = apollo_parser::Parser::new(src).recursion_limit(64).token_limit(2_000_000).parse();
    let errors: Vec<_> = tree.errors().collect();
    let limit = errors.iter().any(|e| e.is_limit());
    let mut roots: BTreeMap<String, &str> =
        [("Query", "query"), ("Mutation", "mutation"), ("Subscription", "subscription")]
            .into_iter()
            .map(|(a, b)| (a.to_string(), b))
            .collect();
    let defs: Vec<_> = tree.document().definitions().collect();
    for d in &defs {
        let types = match d {
            cst::Definition::SchemaDefinition(s) => s.root_operation_type_definitions(),
            cst::Definition::SchemaExtension(s) => s.root_operation_type_definitions(),
            _ => continue,
        };
        for r in types {
            let (Some(k), Some(n)) = (r.operation_type(), r.named_type().and_then(|n| n.name())) else { continue };
            let kind = if k.query_token().is_some() {
                "query"
            } else if k.mutation_token().is_some() {
                "mutation"
            } else {
                "subscription"
            };
            roots.retain(|_, v| *v != kind);
            roots.insert(n.text().to_string(), kind);
        }
    }
    let mut ops = Vec::new();
    for d in &defs {
        let (name, fields) = match d {
            cst::Definition::ObjectTypeDefinition(o) => (o.name(), o.fields_definition()),
            cst::Definition::ObjectTypeExtension(o) => (o.name(), o.fields_definition()),
            _ => continue,
        };
        let (Some(name), Some(fields)) = (name, fields) else { continue };
        let Some(kind) = roots.get(name.text().as_str()) else { continue };
        for f in fields.field_definitions() {
            if let Some(n) = f.name() {
                let _ = f.syntax();
                ops.push(format!("{kind} {}", n.text()));
            }
        }
    }
    if ops.is_empty() && limit {
        return Err("limit".into());
    }
    if ops.is_empty() && !errors.is_empty() {
        return Err(format!("syntax: {}", errors[0].message()));
    }
    Ok(out("graphql", ops, errors.len()))
}

pub fn graphql_gp(src: &str) -> Result<Out, String> {
    use graphql_parser::schema::{Definition, TypeDefinition, parse_schema};
    let doc = parse_schema::<String>(src).map_err(|e| e.to_string())?;
    let mut ops = Vec::new();
    for d in &doc.definitions {
        if let Definition::TypeDefinition(TypeDefinition::Object(o)) = d {
            if matches!(o.name.as_str(), "Query" | "Mutation" | "Subscription") {
                ops.extend(o.fields.iter().map(|f| format!("{} {}", o.name.to_lowercase(), f.name)));
            }
        }
    }
    Ok(out("graphql", ops, 0))
}

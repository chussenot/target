//! The document between the text and the types: YAML and JSON are read into one tree, and the
//! types are read from the tree. So one document has one verdict whatever its form, and a
//! refusal names the path of the field and never quotes its value.

use std::fmt;

use serde::de::{
    self, Deserialize, DeserializeSeed, Deserializer, Expected, IntoDeserializer, MapAccess,
    SeqAccess, Unexpected, Visitor, value::StrDeserializer,
};
use serde::forward_to_deserialize_any;

use super::{Problem, Reason};
use crate::canonical_json::MAX_SAFE_INTEGER;

/// A document as it was written, repeated keys included.
#[derive(Debug, Clone, PartialEq)]
pub(super) enum Tree {
    Null,
    Bool(bool),
    /// An integer canonical JSON can write.
    Integer(i64),
    /// Any other number: a float, or an integer beyond 2^53 - 1 in magnitude.
    OtherNumber,
    Text(String),
    List(Vec<Tree>),
    Map(Vec<(String, Tree)>),
}

impl Tree {
    /// The value of a key of a mapping.
    pub(super) fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Map(members) => members
                .iter()
                .find_map(|(name, value)| (name == key).then_some(value)),
            _ => None,
        }
    }

    /// The mapping without one of its keys. Anything else as it is.
    pub(super) fn without(&self, key: &str) -> Self {
        match self {
            Self::Map(members) => Self::Map(
                members
                    .iter()
                    .filter(|(name, _)| name != key)
                    .cloned()
                    .collect(),
            ),
            other => other.clone(),
        }
    }

    fn integer(value: impl TryInto<i64>) -> Self {
        match value.try_into() {
            Ok(value) if value.unsigned_abs() <= MAX_SAFE_INTEGER => Self::Integer(value),
            _ => Self::OtherNumber,
        }
    }
}

impl<'de> Deserialize<'de> for Tree {
    fn deserialize<D: Deserializer<'de>>(deserializer: D) -> Result<Self, D::Error> {
        struct Whole;

        impl<'de> Visitor<'de> for Whole {
            type Value = Tree;

            fn expecting(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
                f.write_str("a YAML or JSON value")
            }

            fn visit_unit<E>(self) -> Result<Tree, E> {
                Ok(Tree::Null)
            }

            fn visit_none<E>(self) -> Result<Tree, E> {
                Ok(Tree::Null)
            }

            fn visit_bool<E>(self, value: bool) -> Result<Tree, E> {
                Ok(Tree::Bool(value))
            }

            fn visit_i64<E>(self, value: i64) -> Result<Tree, E> {
                Ok(Tree::integer(value))
            }

            fn visit_u64<E>(self, value: u64) -> Result<Tree, E> {
                Ok(Tree::integer(value))
            }

            fn visit_i128<E>(self, value: i128) -> Result<Tree, E> {
                Ok(Tree::integer(value))
            }

            fn visit_u128<E>(self, value: u128) -> Result<Tree, E> {
                Ok(Tree::integer(value))
            }

            fn visit_f64<E>(self, _: f64) -> Result<Tree, E> {
                Ok(Tree::OtherNumber)
            }

            fn visit_str<E>(self, value: &str) -> Result<Tree, E> {
                Ok(Tree::Text(value.to_owned()))
            }

            fn visit_string<E>(self, value: String) -> Result<Tree, E> {
                Ok(Tree::Text(value))
            }

            fn visit_seq<A: SeqAccess<'de>>(self, mut items: A) -> Result<Tree, A::Error> {
                let mut list = Vec::new();
                while let Some(item) = items.next_element()? {
                    list.push(item);
                }
                Ok(Tree::List(list))
            }

            fn visit_map<A: MapAccess<'de>>(self, mut entries: A) -> Result<Tree, A::Error> {
                let mut members = Vec::new();
                while let Some(member) = entries.next_entry()? {
                    members.push(member);
                }
                Ok(Tree::Map(members))
            }
        }

        deserializer.deserialize_any(Whole)
    }
}

impl fmt::Display for Reason {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        if self.field.is_empty() {
            write!(f, "the document {}", self.problem)
        } else {
            write!(f, "`{}` {}", self.field, self.problem)
        }
    }
}

impl std::error::Error for Reason {}

impl Reason {
    fn here(problem: Problem) -> Self {
        Self {
            field: String::new(),
            problem,
        }
    }

    /// A list, a text or a number where the contract has a mapping.
    pub(super) fn not_a_mapping() -> Self {
        Self::here(Problem::Type {
            expected: "a mapping of fields".to_owned(),
        })
    }

    /// The same reason, seen from the mapping or the list that holds the field at `parent`.
    pub(super) fn at(self, parent: &str) -> Self {
        Self {
            field: joined(parent, &self.field),
            problem: self.problem,
        }
    }
}

/// `child`, a path below `parent`: `a` and `b` give `a.b`, `a` and `[0]` give `a[0]`.
fn joined(parent: &str, child: &str) -> String {
    if parent.is_empty() || child.is_empty() || child.starts_with('[') {
        format!("{parent}{child}")
    } else {
        format!("{parent}.{child}")
    }
}

/// Text of the document as a message shows it: on one line, and cut when long.
pub(super) fn shown(text: &str) -> String {
    const LONGEST: usize = 64;
    let mut shown: String = text
        .chars()
        .take(LONGEST)
        .flat_map(char::escape_debug)
        .collect();
    if text.chars().nth(LONGEST).is_some() {
        shown.push('…');
    }
    shown
}

/// What a type expects, in the words of someone who writes a file.
fn expected(what: &dyn Expected) -> String {
    let what = what.to_string();
    match what.as_str() {
        "u8" => "a whole number from 0 to 255".to_owned(),
        "u16" => "a whole number from 0 to 65535".to_owned(),
        "u64" => "a whole number, zero or more".to_owned(),
        "a boolean" => "true or false".to_owned(),
        "a string" => "text".to_owned(),
        "a sequence" => "a list".to_owned(),
        _ => "a mapping of fields".to_owned(),
    }
}

/// serde's errors as reasons. The value found is never kept: it can be anything somebody
/// pasted into the file.
impl de::Error for Reason {
    fn custom<T: fmt::Display>(_: T) -> Self {
        Self::here(Problem::Type {
            expected: "a value of the contract".to_owned(),
        })
    }

    fn invalid_type(_: Unexpected<'_>, what: &dyn Expected) -> Self {
        Self::here(Problem::Type {
            expected: expected(what),
        })
    }

    fn invalid_value(_: Unexpected<'_>, what: &dyn Expected) -> Self {
        Self::here(Problem::Type {
            expected: expected(what),
        })
    }

    fn invalid_length(_: usize, what: &dyn Expected) -> Self {
        Self::here(Problem::Type {
            expected: expected(what),
        })
    }

    fn unknown_variant(found: &str, expected: &'static [&'static str]) -> Self {
        Self::here(Problem::UnknownValue {
            found: shown(found),
            expected,
        })
    }

    fn unknown_field(field: &str, expected: &'static [&'static str]) -> Self {
        Self::here(Problem::UnknownField { expected }).at(&shown(field))
    }

    fn missing_field(field: &'static str) -> Self {
        Self::here(Problem::MissingField).at(field)
    }

    fn duplicate_field(field: &'static str) -> Self {
        Self::here(Problem::RepeatedField).at(field)
    }
}

/// Reads a type from a tree. A `null` and a number canonical JSON cannot write are refused
/// wherever they are met, before the type is asked.
#[derive(Clone, Copy)]
pub(super) struct Reader<'a>(pub(super) &'a Tree);

impl<'de> Deserializer<'de> for Reader<'de> {
    type Error = Reason;

    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Reason> {
        match self.0 {
            Tree::Null => Err(Reason::here(Problem::Null)),
            Tree::OtherNumber => Err(Reason::here(Problem::Number)),
            Tree::Bool(value) => visitor.visit_bool(*value),
            Tree::Integer(value) => match u64::try_from(*value) {
                Ok(value) => visitor.visit_u64(value),
                Err(_) => visitor.visit_i64(*value),
            },
            Tree::Text(text) => visitor.visit_borrowed_str(text),
            Tree::List(items) => visitor.visit_seq(Items { items, next: 0 }),
            Tree::Map(members) => visitor.visit_map(Members { members, next: 0 }),
        }
    }

    /// serde also reads a struct from the list of its values: a document says its fields.
    fn deserialize_struct<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Reason> {
        match self.0 {
            Tree::List(_) => Err(Reason::not_a_mapping()),
            _ => self.deserialize_any(visitor),
        }
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Reason> {
        match self.0 {
            Tree::Null => Err(Reason::here(Problem::Null)),
            _ => visitor.visit_some(self),
        }
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        _: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Reason> {
        match self.0 {
            Tree::Null => Err(Reason::here(Problem::Null)),
            Tree::OtherNumber => Err(Reason::here(Problem::Number)),
            Tree::Text(text) => {
                let name: StrDeserializer<'_, Reason> = text.as_str().into_deserializer();
                visitor.visit_enum(name)
            }
            _ => Err(Reason::here(Problem::Type {
                expected: "text".to_owned(),
            })),
        }
    }

    forward_to_deserialize_any! {
        bool i8 i16 i32 i64 i128 u8 u16 u32 u64 u128 f32 f64 char str string bytes byte_buf
        unit unit_struct newtype_struct seq tuple tuple_struct map identifier ignored_any
    }
}

struct Items<'a> {
    items: &'a [Tree],
    next: usize,
}

impl<'de> SeqAccess<'de> for Items<'de> {
    type Error = Reason;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Reason> {
        let Some(item) = self.items.get(self.next) else {
            return Ok(None);
        };
        let place = format!("[{}]", self.next);
        self.next += 1;
        seed.deserialize(Reader(item))
            .map(Some)
            .map_err(|reason| reason.at(&place))
    }
}

struct Members<'a> {
    members: &'a [(String, Tree)],
    next: usize,
}

impl<'de> MapAccess<'de> for Members<'de> {
    type Error = Reason;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Reason> {
        let Some((key, _)) = self.members.get(self.next) else {
            return Ok(None);
        };
        // Seen here and not left to the types: a tagged enum buffers its fields.
        if self.members[..self.next]
            .iter()
            .any(|(seen, _)| seen == key)
        {
            return Err(Reason::here(Problem::RepeatedField).at(&shown(key)));
        }
        let name: StrDeserializer<'_, Reason> = key.as_str().into_deserializer();
        seed.deserialize(name).map(Some)
    }

    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value, Reason> {
        let Some((key, value)) = self.members.get(self.next) else {
            return Err(Reason::here(Problem::MissingField));
        };
        self.next += 1;
        seed.deserialize(Reader(value))
            .map_err(|reason| reason.at(&shown(key)))
    }
}

//! The document between the text and the types: YAML and JSON are read into one tree, and the
//! types are read from the tree. So one document has one verdict whatever its form, and a
//! refusal names the path of the field and never quotes its value.

use std::cell::RefCell;
use std::collections::BTreeSet;
use std::fmt;

use serde::de::{
    self, Deserialize, DeserializeSeed, Deserializer, IntoDeserializer, MapAccess, SeqAccess,
    Visitor, value::StrDeserializer,
};
use serde::forward_to_deserialize_any;

use super::{Problem, Reason, Reasons, tagged};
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
    fn get(&self, key: &str) -> Option<&Self> {
        match self {
            Self::Map(members) => members
                .iter()
                .find_map(|(name, value)| (name == key).then_some(value)),
            _ => None,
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

/// `child`, a path below `parent`: `a` and `b` give `a.b`, `a` and `[0]` give `a[0]`.
fn joined(parent: &str, child: &str) -> String {
    if parent.is_empty() || child.is_empty() || child.starts_with('[') {
        format!("{parent}{child}")
    } else {
        format!("{parent}.{child}")
    }
}

/// Text of the document as a message shows it: on one line, and cut when long.
pub(crate) fn shown(text: &str) -> String {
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

/// The reader below refuses every document itself, with a path: serde has nothing to add.
impl de::Error for Reason {
    fn custom<T: fmt::Display>(_: T) -> Self {
        Self {
            field: String::new(),
            problem: a("value of the contract"),
        }
    }
}

fn a(what: &str) -> Problem {
    Problem::Type {
        expected: format!("a {what}"),
    }
}

/// What stands where a type is asked for.
#[derive(Clone, Copy)]
enum Found<'a> {
    Value(&'a Tree),
    /// The mapping does not have the field: only an optional one takes that.
    Absent,
    /// Something above was refused, or this: any value of the type does, and no reason is given.
    Filler,
}

/// Reads a type from a tree, whatever is wrong with the tree: each defect is added to `refused`
/// with its path, and the type gets a filler for the value. Once `refused` is full, nothing more
/// is read. A `null` and a number canonical
/// JSON cannot write are refused wherever they are met.
pub(super) struct Reader<'a, 'r> {
    found: Found<'a>,
    path: String,
    refused: &'r RefCell<Reasons>,
    /// The key that said the variant, for the fields of a tagged enum.
    tag: Option<&'static str>,
}

/// The struct whose fields are all optional, some of them lists: a list that is absent is empty.
const ALL_OPTIONAL: &str = "ResolutionEvidence";

impl<'a, 'r> Reader<'a, 'r> {
    pub(super) const fn new(tree: &'a Tree, refused: &'r RefCell<Reasons>) -> Self {
        Self {
            found: Found::Value(tree),
            path: String::new(),
            refused,
            tag: None,
        }
    }

    pub(super) fn path(&self) -> &str {
        &self.path
    }

    const fn at(&self, found: Found<'a>, path: String) -> Self {
        Self {
            found,
            path,
            refused: self.refused,
            tag: None,
        }
    }

    fn refuse(&self, problem: Problem) {
        self.refuse_at(self.path.clone(), problem);
    }

    fn refuse_at(&self, field: String, problem: Problem) {
        self.refused.borrow_mut().push(Reason { field, problem });
    }

    /// Whether there are more reasons than are given: nothing more is worth reading.
    fn is_done(&self) -> bool {
        self.refused.borrow().is_full()
    }

    /// The value as `take` reads it. `None`, for a filler, when there is nothing to read or
    /// when it is refused: it must be `expected`.
    fn take<T>(&self, expected: Problem, take: impl Fn(&'a Tree) -> Option<T>) -> Option<T> {
        let problem = match self.found {
            Found::Filler => return None,
            Found::Absent => Problem::MissingField,
            Found::Value(Tree::Null) => Problem::Null,
            Found::Value(Tree::OtherNumber) => Problem::Number,
            Found::Value(tree) => match take(tree) {
                Some(taken) => return Some(taken),
                None => expected,
            },
        };
        self.refuse(problem);
        None
    }

    fn members(&self) -> Option<&'a [(String, Tree)]> {
        self.take(a("mapping of fields"), |tree| match tree {
            Tree::Map(members) => Some(members.as_slice()),
            _ => None,
        })
    }

    /// One of `names`, or the first for a filler.
    fn name(&self, names: &'static [&'static str]) -> &'static str {
        let text = Problem::Type {
            expected: "text".to_owned(),
        };
        let name = self.take(text, |tree| match tree {
            Tree::Text(found) => Some(found),
            _ => None,
        });
        let known = name.and_then(|found| {
            let known = names.iter().copied().find(|name| name == found);
            if known.is_none() {
                self.refuse(Problem::UnknownValue {
                    found: shown(found),
                    expected: names,
                });
            }
            known
        });
        known.or_else(|| names.first().copied()).unwrap_or_default()
    }

    /// The variant of a tagged enum, one of `names`, and a reader of its other fields. When the
    /// variant is not known its fields are not either: they are not judged.
    pub(super) fn variant(self, names: &'static [&'static str]) -> (&'static str, Self) {
        const TAG: &str = "kind";
        let tag = match self.members() {
            Some(_) => match self.found {
                Found::Value(tree) => tree.get(TAG).map_or(Found::Absent, Found::Value),
                other => other,
            },
            None => Found::Filler,
        };
        let refused = self.refused.borrow().len();
        let name = self.at(tag, joined(&self.path, TAG)).name(names);
        let known = !matches!(tag, Found::Filler) && self.refused.borrow().len() == refused;
        let found = if known { self.found } else { Found::Filler };
        let fields = Self {
            found,
            tag: Some(TAG),
            ..self
        };
        (name, fields)
    }

    fn integer(&self, most: u64, expected: &str) -> u64 {
        let taken = self.take(a(expected), |tree| match tree {
            Tree::Integer(value) => u64::try_from(*value).ok().filter(|value| *value <= most),
            _ => None,
        });
        taken.unwrap_or(0)
    }
}

impl<'de> Deserializer<'de> for Reader<'de, '_> {
    type Error = Reason;

    /// Only a tagged enum of the contract asks for any value: every other type says what it is.
    fn deserialize_any<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Reason> {
        tagged(self)?
            .deserialize_any(visitor)
            .map_err(de::Error::custom)
    }

    fn deserialize_bool<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Reason> {
        let expected = Problem::Type {
            expected: "true or false".to_owned(),
        };
        let taken = self.take(expected, |tree| match tree {
            Tree::Bool(value) => Some(*value),
            _ => None,
        });
        visitor.visit_bool(taken.unwrap_or_default())
    }

    fn deserialize_u8<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Reason> {
        visitor.visit_u64(self.integer(u8::MAX.into(), "whole number from 0 to 255"))
    }

    fn deserialize_u16<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Reason> {
        visitor.visit_u64(self.integer(u16::MAX.into(), "whole number from 0 to 65535"))
    }

    fn deserialize_u64<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Reason> {
        visitor.visit_u64(self.integer(u64::MAX, "whole number, zero or more"))
    }

    fn deserialize_str<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Reason> {
        let expected = Problem::Type {
            expected: "text".to_owned(),
        };
        let taken = self.take(expected, |tree| match tree {
            Tree::Text(text) => Some(text.as_str()),
            _ => None,
        });
        visitor.visit_borrowed_str(taken.unwrap_or_default())
    }

    fn deserialize_string<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Reason> {
        self.deserialize_str(visitor)
    }

    fn deserialize_option<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Reason> {
        match self.found {
            Found::Value(Tree::Null) => {
                self.refuse(Problem::Null);
                visitor.visit_none()
            }
            Found::Value(_) => visitor.visit_some(self),
            Found::Absent | Found::Filler => visitor.visit_none(),
        }
    }

    fn deserialize_seq<V: Visitor<'de>>(self, visitor: V) -> Result<V::Value, Reason> {
        let items = self.take(a("list"), |tree| match tree {
            Tree::List(items) => Some(items.as_slice()),
            _ => None,
        });
        visitor.visit_seq(Items {
            list: self,
            items: items.unwrap_or_default(),
            next: 0,
        })
    }

    /// serde also reads a struct from the list of its values: a document says its fields.
    fn deserialize_struct<V: Visitor<'de>>(
        self,
        name: &'static str,
        fields: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Reason> {
        let members = self.members();
        visitor.visit_map(Members {
            absent: match members {
                None => Some(Found::Filler),
                Some(_) if name == ALL_OPTIONAL => None,
                Some(_) => Some(Found::Absent),
            },
            members: members.unwrap_or_default().iter(),
            mapping: self,
            fields,
            seen: BTreeSet::new(),
            value: None,
        })
    }

    fn deserialize_enum<V: Visitor<'de>>(
        self,
        _: &'static str,
        variants: &'static [&'static str],
        visitor: V,
    ) -> Result<V::Value, Reason> {
        let name: StrDeserializer<'_, Reason> = self.name(variants).into_deserializer();
        visitor.visit_enum(name)
    }

    forward_to_deserialize_any! {
        i8 i16 i32 i64 i128 u32 u128 f32 f64 char bytes byte_buf
        unit unit_struct newtype_struct tuple tuple_struct map identifier ignored_any
    }
}

struct Items<'a, 'r> {
    list: Reader<'a, 'r>,
    items: &'a [Tree],
    next: usize,
}

impl<'de> SeqAccess<'de> for Items<'de, '_> {
    type Error = Reason;

    fn next_element_seed<T: DeserializeSeed<'de>>(
        &mut self,
        seed: T,
    ) -> Result<Option<T::Value>, Reason> {
        let Some(item) = self.items.get(self.next).filter(|_| !self.list.is_done()) else {
            return Ok(None);
        };
        let path = joined(&self.list.path, &format!("[{}]", self.next));
        self.next += 1;
        seed.deserialize(self.list.at(Found::Value(item), path))
            .map(Some)
    }
}

/// The fields of a struct: those of the mapping in its order, then those it does not have.
struct Members<'a, 'r> {
    mapping: Reader<'a, 'r>,
    members: std::slice::Iter<'a, (String, Tree)>,
    fields: &'static [&'static str],
    /// What stands for a field the mapping does not have. `None` leaves it to the type.
    absent: Option<Found<'a>>,
    seen: BTreeSet<&'a str>,
    value: Option<Reader<'a, 'r>>,
}

impl<'a> Members<'a, '_> {
    /// The next field, and what stands for it. A key of another name, or a second time the
    /// same, is refused and passed.
    fn next(&mut self) -> Option<(&'static str, Found<'a>)> {
        for (key, value) in self.members.by_ref() {
            if self.mapping.is_done() {
                return None;
            }
            let path = || joined(&self.mapping.path, &shown(key));
            if !self.seen.insert(key) {
                self.mapping.refuse_at(path(), Problem::RepeatedField);
            } else if self.mapping.tag != Some(key) {
                match self.fields.iter().find(|field| *field == key) {
                    Some(field) => return Some((field, Found::Value(value))),
                    None => self.mapping.refuse_at(
                        path(),
                        Problem::UnknownField {
                            expected: self.fields,
                        },
                    ),
                }
            }
        }
        let absent = self.absent?;
        let field = self.fields.iter().find(|field| self.seen.insert(field))?;
        Some((field, absent))
    }
}

impl<'de> MapAccess<'de> for Members<'de, '_> {
    type Error = Reason;

    fn next_key_seed<K: DeserializeSeed<'de>>(
        &mut self,
        seed: K,
    ) -> Result<Option<K::Value>, Reason> {
        let Some((field, found)) = self.next() else {
            return Ok(None);
        };
        self.value = Some(self.mapping.at(found, joined(&self.mapping.path, field)));
        let name: StrDeserializer<'_, Reason> = field.into_deserializer();
        seed.deserialize(name).map(Some)
    }

    fn next_value_seed<T: DeserializeSeed<'de>>(&mut self, seed: T) -> Result<T::Value, Reason> {
        match self.value.take() {
            Some(value) => seed.deserialize(value),
            None => Err(de::Error::custom("")),
        }
    }
}

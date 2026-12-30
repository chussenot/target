//! Canonical JSON by RFC 8785 (JSON Canonicalization Scheme), restricted to what a snapshot's
//! content holds: no floating-point value exists there, so a number is an integer written in
//! plain decimal. A float, or an integer that an IEEE 754 double cannot hold exactly, is an
//! error and never a silently rounded value.
//!
//! Object keys are sorted by their UTF-16 code units, strings are written as UTF-8 with the
//! escapes of RFC 8785 §3.2.2.2 and nothing else, and no whitespace is written.

use serde::Serialize;
use serde_json::Value;
use sha2::{Digest, Sha256};

mod direct;

/// The largest integer magnitude RFC 8785 serializes exactly: 2^53 - 1.
pub const MAX_SAFE_INTEGER: u64 = 9_007_199_254_740_991;

/// Why a value has no canonical JSON form here.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum CanonicalJsonError {
    /// The value holds a floating-point number.
    #[error("canonical JSON here holds integers only, found the number {0}")]
    Float(String),
    /// The value holds an integer beyond 2^53 - 1 in magnitude.
    #[error("the integer {0} is outside the range RFC 8785 serializes exactly")]
    IntegerOutOfRange(String),
    /// The value could not be turned into JSON at all.
    #[error("the value cannot be represented as JSON: {0}")]
    NotJson(String),
}

/// The canonical JSON bytes of any serializable value.
///
/// The value is written as it is serialized, one buffer per object and no tree of the whole
/// document. A value this cannot write so (a float, an integer out of range, a map whose
/// keys are not strings, two members of one name) goes through [`serde_json::Value`] and
/// [`write_value`] instead, which give the answer or the error: both ways write the same
/// bytes for every value the first one accepts.
///
/// # Errors
///
/// Fails when the value is not JSON, or holds a float or an integer beyond 2^53 - 1.
pub fn to_canonical_json<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, CanonicalJsonError> {
    let mut out = Vec::new();
    if value.serialize(direct::Writer::new(&mut out)).is_ok() {
        return Ok(out);
    }
    out.clear();
    through_value(value, &mut out)?;
    Ok(out)
}

/// The canonical JSON of `value`, by way of the tree of the whole document.
fn through_value<T: Serialize + ?Sized>(
    value: &T,
    out: &mut Vec<u8>,
) -> Result<(), CanonicalJsonError> {
    let value =
        serde_json::to_value(value).map_err(|e| CanonicalJsonError::NotJson(e.to_string()))?;
    write_value(&value, out)
}

/// The order of two object keys: by their UTF-16 code units (RFC 8785 §3.2.3).
fn key_order(a: &str, b: &str) -> std::cmp::Ordering {
    if a.is_ascii() && b.is_ascii() {
        a.as_bytes().cmp(b.as_bytes())
    } else {
        a.encode_utf16().cmp(b.encode_utf16())
    }
}

/// Appends the canonical JSON of `value` to `out`.
///
/// # Errors
///
/// Fails when the value holds a float or an integer beyond 2^53 - 1.
pub fn write_value(value: &Value, out: &mut Vec<u8>) -> Result<(), CanonicalJsonError> {
    match value {
        Value::Null => out.extend_from_slice(b"null"),
        Value::Bool(true) => out.extend_from_slice(b"true"),
        Value::Bool(false) => out.extend_from_slice(b"false"),
        Value::Number(number) => write_number(number, out)?,
        Value::String(string) => write_string(string, out),
        Value::Array(items) => {
            out.push(b'[');
            for (index, item) in items.iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                write_value(item, out)?;
            }
            out.push(b']');
        }
        Value::Object(members) => {
            let mut members: Vec<(&String, &Value)> = members.iter().collect();
            members.sort_by(|(a, _), (b, _)| key_order(a, b));
            out.push(b'{');
            for (index, (key, member)) in members.into_iter().enumerate() {
                if index > 0 {
                    out.push(b',');
                }
                write_string(key, out);
                out.push(b':');
                write_value(member, out)?;
            }
            out.push(b'}');
        }
    }
    Ok(())
}

fn write_number(number: &serde_json::Number, out: &mut Vec<u8>) -> Result<(), CanonicalJsonError> {
    let in_range = if let Some(unsigned) = number.as_u64() {
        unsigned <= MAX_SAFE_INTEGER
    } else if let Some(signed) = number.as_i64() {
        signed.unsigned_abs() <= MAX_SAFE_INTEGER
    } else if number.is_f64() {
        return Err(CanonicalJsonError::Float(number.to_string()));
    } else {
        false
    };
    if !in_range {
        return Err(CanonicalJsonError::IntegerOutOfRange(number.to_string()));
    }
    out.extend_from_slice(number.to_string().as_bytes());
    Ok(())
}

pub(crate) fn write_string(string: &str, out: &mut Vec<u8>) {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    out.push(b'"');
    for byte in string.bytes() {
        match byte {
            b'"' => out.extend_from_slice(b"\\\""),
            b'\\' => out.extend_from_slice(b"\\\\"),
            0x08 => out.extend_from_slice(b"\\b"),
            0x09 => out.extend_from_slice(b"\\t"),
            0x0a => out.extend_from_slice(b"\\n"),
            0x0c => out.extend_from_slice(b"\\f"),
            0x0d => out.extend_from_slice(b"\\r"),
            0x00..=0x1f => {
                out.extend_from_slice(b"\\u00");
                out.push(HEX[usize::from(byte >> 4)]);
                out.push(HEX[usize::from(byte & 0x0f)]);
            }
            // Everything else, multi-byte UTF-8 sequences included, is written as it is.
            _ => out.push(byte),
        }
    }
    out.push(b'"');
}

/// The SHA-256 of `bytes`, as 64 lower-case hexadecimal characters.
#[must_use]
pub fn sha256_hex(bytes: &[u8]) -> String {
    const HEX: &[u8; 16] = b"0123456789abcdef";
    let digest = Sha256::digest(bytes);
    let mut hex = String::with_capacity(digest.len() * 2);
    for byte in digest {
        hex.push(char::from(HEX[usize::from(byte >> 4)]));
        hex.push(char::from(HEX[usize::from(byte & 0x0f)]));
    }
    hex
}

#[cfg(test)]
mod tests {
    use super::*;
    use serde_json::json;

    fn canonical(value: &Value) -> String {
        let bytes = to_canonical_json(value).expect("the value is canonicalizable");
        String::from_utf8(bytes).expect("canonical JSON is UTF-8")
    }

    #[test]
    fn literals_and_integers_are_written_plainly() {
        assert_eq!(
            canonical(&json!([
                null,
                true,
                false,
                0,
                7,
                -7,
                9_007_199_254_740_991_u64
            ])),
            "[null,true,false,0,7,-7,9007199254740991]"
        );
    }

    #[test]
    fn no_whitespace_is_written() {
        assert_eq!(
            canonical(&json!({"a": [1, 2, {"b": "c"}], "d": {}})),
            r#"{"a":[1,2,{"b":"c"}],"d":{}}"#
        );
    }

    #[test]
    fn control_characters_use_the_short_escapes_or_lower_case_hex() {
        assert_eq!(canonical(&json!("\u{8}\t\n\u{c}\r")), r#""\b\t\n\f\r""#);
        assert_eq!(
            canonical(&json!("\u{0}\u{1}\u{b}\u{e}\u{1b}\u{1f}")),
            r#""\u0000\u0001\u000b\u000e\u001b\u001f""#
        );
    }

    #[test]
    fn quote_and_backslash_are_escaped_and_nothing_else_is() {
        assert_eq!(canonical(&json!("a\"b\\c")), r#""a\"b\\c""#);
        // Solidus, DEL, HTML-sensitive characters and U+2028 stay literal.
        assert_eq!(
            canonical(&json!("/\u{7f}<>&'\u{2028}")),
            "\"/\u{7f}<>&'\u{2028}\""
        );
    }

    #[test]
    fn non_ascii_and_non_bmp_characters_are_written_as_utf8() {
        let bytes = to_canonical_json(&json!("\u{20ac}\u{1f600}")).expect("canonicalizable");
        assert_eq!(
            bytes,
            [0x22, 0xe2, 0x82, 0xac, 0xf0, 0x9f, 0x98, 0x80, 0x22]
        );
    }

    #[test]
    fn keys_are_sorted_by_utf16_code_units() {
        // U+FB33 is one unit, 0xFB33; U+1F600 is the pair 0xD83D 0xDE00 and sorts before it,
        // although its UTF-8 bytes and its code point sort after.
        let value = json!({"\u{fb33}": 1, "\u{1f600}": 2, "\u{20ac}": 3});
        assert_eq!(
            canonical(&value),
            "{\"\u{20ac}\":3,\"\u{1f600}\":2,\"\u{fb33}\":1}"
        );
    }

    #[test]
    fn keys_sort_as_in_the_rfc_8785_example() {
        // RFC 8785 §3.2.3.
        let value = json!({
            "\u{20ac}": "Euro Sign",
            "\r": "Carriage Return",
            "\u{fb33}": "Hebrew Letter Dalet With Dagesh",
            "1": "One",
            "\u{1f600}": "Emoji: Grinning Face",
            "\u{80}": "Control",
            "\u{f6}": "Latin Small Letter O With Diaeresis"
        });
        let expected = concat!(
            "{\"\\r\":\"Carriage Return\",",
            "\"1\":\"One\",",
            "\"\u{80}\":\"Control\",",
            "\"\u{f6}\":\"Latin Small Letter O With Diaeresis\",",
            "\"\u{20ac}\":\"Euro Sign\",",
            "\"\u{1f600}\":\"Emoji: Grinning Face\",",
            "\"\u{fb33}\":\"Hebrew Letter Dalet With Dagesh\"}"
        );
        assert_eq!(canonical(&value), expected);
    }

    #[test]
    fn keys_are_sorted_at_every_depth_and_a_prefix_sorts_first() {
        assert_eq!(
            canonical(&json!({"b": {"z": 1, "a": 2}, "ab": 0, "a": [{"d": 1, "c": 2}]})),
            r#"{"a":[{"c":2,"d":1}],"ab":0,"b":{"a":2,"z":1}}"#
        );
    }

    #[test]
    fn array_order_is_kept() {
        assert_eq!(canonical(&json!(["b", "a", "c"])), r#"["b","a","c"]"#);
    }

    #[test]
    fn a_float_is_refused() {
        assert_eq!(
            to_canonical_json(&json!({"a": 1.5})),
            Err(CanonicalJsonError::Float("1.5".to_owned()))
        );
        assert!(matches!(
            to_canonical_json(&1.0_f64),
            Err(CanonicalJsonError::Float(_))
        ));
    }

    #[test]
    fn an_integer_beyond_the_exact_range_is_refused() {
        assert_eq!(
            to_canonical_json(&(MAX_SAFE_INTEGER + 1)),
            Err(CanonicalJsonError::IntegerOutOfRange(
                "9007199254740992".to_owned()
            ))
        );
        assert!(matches!(
            to_canonical_json(&i64::MIN),
            Err(CanonicalJsonError::IntegerOutOfRange(_))
        ));
        assert_eq!(
            to_canonical_json(&-9_007_199_254_740_991_i64),
            Ok(b"-9007199254740991".to_vec())
        );
    }

    /// Both ways of writing `value`: as it is serialized, and through the tree.
    fn both_ways<T: Serialize + ?Sized>(value: &T) -> (Option<String>, String) {
        let mut out = Vec::new();
        let direct = value
            .serialize(direct::Writer::new(&mut out))
            .ok()
            .map(|()| String::from_utf8(out).expect("canonical JSON is UTF-8"));
        let mut out = Vec::new();
        through_value(value, &mut out).expect("the value is canonicalizable");
        (
            direct,
            String::from_utf8(out).expect("canonical JSON is UTF-8"),
        )
    }

    #[derive(Serialize)]
    #[serde(rename_all = "camelCase")]
    struct Record {
        zebra_count: u32,
        name: String,
        #[serde(rename = "type")]
        kind: Option<String>,
        absent: Option<String>,
        tags: Vec<String>,
        shape: Shape,
        shapes: Vec<Shape>,
        by_name: std::collections::BTreeMap<String, Untagged>,
        pair: (i64, bool),
        unit: (),
        letter: char,
        wrapped: Wrapped,
    }

    #[derive(Serialize)]
    #[serde(rename_all = "kebab-case")]
    enum Shape {
        NoOperations,
        Radius(u8),
        Corner(i8, i8),
        Named { width: u16, height: u16 },
    }

    #[derive(Serialize)]
    #[serde(untagged)]
    enum Untagged {
        Http { path: String, method: String },
        Text(String),
    }

    #[derive(Serialize)]
    struct Wrapped(Vec<Option<u64>>);

    fn record() -> Record {
        Record {
            zebra_count: 7,
            name: "caf\u{e9} \"quoted\" \\ \n \u{1} \u{1f600}".to_owned(),
            kind: Some("service".to_owned()),
            absent: None,
            tags: vec!["b".to_owned(), "a".to_owned()],
            shape: Shape::NoOperations,
            shapes: vec![
                Shape::Radius(3),
                Shape::Corner(-1, 2),
                Shape::Named {
                    width: 4,
                    height: 5,
                },
            ],
            by_name: [
                (
                    "\u{fb33}".to_owned(),
                    Untagged::Http {
                        path: "/items".to_owned(),
                        method: "get".to_owned(),
                    },
                ),
                ("\u{1f600}".to_owned(), Untagged::Text("grin".to_owned())),
                ("a".to_owned(), Untagged::Text(String::new())),
            ]
            .into(),
            pair: (-9_007_199_254_740_991, true),
            unit: (),
            letter: '\u{20ac}',
            wrapped: Wrapped(vec![Some(MAX_SAFE_INTEGER), None]),
        }
    }

    #[test]
    fn a_value_written_as_it_is_serialized_has_the_bytes_the_tree_gives() {
        let (direct, through) = both_ways(&record());
        assert_eq!(direct.as_deref(), Some(through.as_str()));
        // The keys of a map are sorted by UTF-16 code units, not by code points: the
        // surrogate pair of the emoji sorts before U+FB33.
        assert!(through.contains("\"byName\":{\"a\":\"\",\"\u{1f600}\":\"grin\",\"\u{fb33}\":{"));
        assert!(through.starts_with("{\"absent\":null,\"byName\":"));
        assert!(through.ends_with("\"zebraCount\":7}"));

        // The vector of RFC 8785 §3.2.3, and nested documents, written directly.
        for value in [
            json!({"\u{20ac}": 1, "\r": 2, "\u{fb33}": 3, "1": 4, "\u{1f600}": 5, "\u{80}": 6, "\u{f6}": 7}),
            json!([{"b": {"z": [], "a": {}}, "ab": null, "a": [true, false, -3]}]),
            json!("plain"),
            json!(null),
        ] {
            let (direct, through) = both_ways(&value);
            assert_eq!(direct.as_deref(), Some(through.as_str()), "{value}");
        }
    }

    #[test]
    fn what_cannot_be_written_directly_is_written_through_the_tree() {
        // A map whose keys are numbers: the tree writes them as strings.
        let by_number = std::collections::BTreeMap::from([(10_u32, "ten"), (9, "nine")]);
        assert!(
            by_number
                .serialize(direct::Writer::new(&mut Vec::new()))
                .is_err()
        );
        assert_eq!(
            to_canonical_json(&by_number),
            Ok(br#"{"10":"ten","9":"nine"}"#.to_vec())
        );

        // Two members of one name: the tree keeps the last one.
        #[derive(Serialize)]
        struct Twice {
            name: u8,
            #[serde(flatten)]
            more: std::collections::BTreeMap<String, u8>,
        }
        let twice = Twice {
            name: 1,
            more: [("name".to_owned(), 2)].into(),
        };
        assert!(
            twice
                .serialize(direct::Writer::new(&mut Vec::new()))
                .is_err()
        );
        assert_eq!(to_canonical_json(&twice), Ok(br#"{"name":2}"#.to_vec()));

        // A float that is not finite is `null` in a tree; a finite one is the error.
        assert_eq!(to_canonical_json(&f64::NAN), Ok(b"null".to_vec()));
        assert!(
            1.5_f64
                .serialize(direct::Writer::new(&mut Vec::new()))
                .is_err()
        );

        // Bytes are an array of numbers in a tree.
        struct Bytes;
        impl Serialize for Bytes {
            fn serialize<S: serde::Serializer>(&self, serializer: S) -> Result<S::Ok, S::Error> {
                serializer.serialize_bytes(&[1, 2])
            }
        }
        assert_eq!(to_canonical_json(&Bytes), Ok(b"[1,2]".to_vec()));
    }

    #[test]
    fn an_error_is_the_same_whichever_way_was_tried_first() {
        #[derive(Serialize)]
        struct Late {
            b: f64,
            a: u64,
        }
        // The tree is written in key order: the integer of `a` is met before the float.
        assert_eq!(
            to_canonical_json(&Late {
                b: 1.5,
                a: MAX_SAFE_INTEGER + 1
            }),
            Err(CanonicalJsonError::IntegerOutOfRange(
                "9007199254740992".to_owned()
            ))
        );
    }
}

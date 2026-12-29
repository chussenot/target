//! Canonical JSON by RFC 8785 (JSON Canonicalization Scheme), restricted to what a snapshot's
//! content holds: no floating-point value exists there, so a number is an integer written in
//! plain decimal. A float, or an integer that an IEEE 754 double cannot hold exactly, is an
//! error and never a silently rounded value.
//!
//! Object keys are sorted by their UTF-16 code units, strings are written as UTF-8 with the
//! escapes of RFC 8785 §3.2.2.2 and nothing else, and no whitespace is written.

use serde::Serialize;
use serde_json::Value;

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
/// # Errors
///
/// Fails when the value is not JSON, or holds a float or an integer beyond 2^53 - 1.
pub fn to_canonical_json<T: Serialize + ?Sized>(value: &T) -> Result<Vec<u8>, CanonicalJsonError> {
    let value =
        serde_json::to_value(value).map_err(|e| CanonicalJsonError::NotJson(e.to_string()))?;
    let mut out = Vec::new();
    write_value(&value, &mut out)?;
    Ok(out)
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
            members.sort_by(|(a, _), (b, _)| a.encode_utf16().cmp(b.encode_utf16()));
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

fn write_string(string: &str, out: &mut Vec<u8>) {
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
}

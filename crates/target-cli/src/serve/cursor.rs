//! The cursor of a paged list (spec `http-api`, "Cursor pagination bound to a snapshot").
//!
//! A cursor says where the next page starts: in which snapshot, in which list of it, and
//! at which position. A snapshot never changes, so a position in one of its lists is
//! stable: following cursors gives every item once, whatever is refreshed meanwhile.
//!
//! To a client it is an opaque word. The service checks every cursor it is given: its
//! form, a check sum over its three parts, and that the list it was issued for is the list
//! asked. One that fails is a `400`; one whose snapshot is no longer held is a `410`. The
//! check sum has no key: a cursor grants nothing, it only names a position in a list the
//! client may read anyway, and the check is there to refuse a cursor that was cut or edited
//! rather than to keep a secret.

use sha2::{Digest, Sha256};

use target_core::model::SnapshotId;

use super::extract::CURSOR_PARAM;
use super::problem::Problem;

/// The form of the cursors this version issues.
const VERSION: &str = "c1";

/// The characters of a list digest and of a check sum.
const DIGEST_CHARS: usize = 16;

/// Where a page starts.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct Cursor {
    /// The snapshot the list was read from.
    pub snapshot: SnapshotId,
    /// The digest of the list: [`list_digest`] of what was asked, order and filters.
    pub list: String,
    /// The number of items before the page.
    pub offset: usize,
}

fn hex(bytes: &[u8]) -> String {
    bytes.iter().map(|byte| format!("{byte:02x}")).collect()
}

fn digest(parts: &[&str]) -> String {
    let mut hasher = Sha256::new();
    for part in parts {
        hasher.update(part.as_bytes());
        // A separator no part holds: two lists of parts never give the same bytes.
        hasher.update([0]);
    }
    let mut text = hex(&hasher.finalize());
    text.truncate(DIGEST_CHARS);
    text
}

/// The digest of a list: of `description`, the text that says which list it is.
#[must_use]
pub fn list_digest(description: &str) -> String {
    digest(&["target list", description])
}

fn malformed() -> Problem {
    Problem::invalid_parameter(
        CURSOR_PARAM,
        "not a cursor this service issued; start again without a cursor",
    )
}

impl Cursor {
    /// The cursor as the client is given it.
    #[must_use]
    pub fn encode(&self) -> String {
        let offset = self.offset.to_string();
        let check = digest(&[VERSION, self.snapshot.as_str(), &self.list, &offset]);
        let plain = format!(
            "{VERSION}.{}.{}.{offset}.{check}",
            self.snapshot.as_str(),
            self.list
        );
        hex(plain.as_bytes())
    }

    /// Reads a cursor the client sent.
    ///
    /// # Errors
    ///
    /// A `400` naming `cursor` when it is not a cursor this service issued. The problem
    /// repeats nothing of what was sent.
    pub fn decode(cursor: &str) -> Result<Self, Problem> {
        let plain = unhex(cursor).ok_or_else(malformed)?;
        let parts: Vec<&str> = plain.split('.').collect();
        let [version, snapshot, list, offset, check] = parts.as_slice() else {
            return Err(malformed());
        };
        let well_formed = *version == VERSION
            && list.len() == DIGEST_CHARS
            // One form for one position: no sign, no leading zero.
            && offset.parse::<usize>().is_ok_and(|read| read.to_string() == *offset)
            && *check == digest(&[version, snapshot, list, offset]);
        if !well_formed {
            return Err(malformed());
        }
        Ok(Self {
            snapshot: snapshot.parse().map_err(|_| malformed())?,
            list: (*list).to_owned(),
            offset: offset.parse().map_err(|_| malformed())?,
        })
    }
}

/// The text a cursor encodes, when it is lower-case hexadecimal of ASCII text.
fn unhex(cursor: &str) -> Option<String> {
    let bytes = cursor.as_bytes();
    if bytes.is_empty() || !bytes.len().is_multiple_of(2) {
        return None;
    }
    let digit = |byte: u8| match byte {
        b'0'..=b'9' => Some(byte - b'0'),
        b'a'..=b'f' => Some(byte - b'a' + 10),
        _ => None,
    };
    let mut plain = String::with_capacity(bytes.len() / 2);
    for &[high, low] in bytes.as_chunks::<2>().0 {
        let byte = digit(high)? * 16 + digit(low)?;
        if !byte.is_ascii_graphic() {
            return None;
        }
        plain.push(char::from(byte));
    }
    Some(plain)
}

#[cfg(test)]
mod tests {
    use super::*;

    fn cursor(offset: usize) -> Cursor {
        Cursor {
            snapshot: "ab".repeat(32).parse().expect("an id"),
            list: list_digest("by blast radius"),
            offset,
        }
    }

    #[test]
    fn a_cursor_is_read_back_as_it_was_issued() {
        for offset in [0, 1, 50, 9_999] {
            let issued = cursor(offset);
            let text = issued.encode();
            assert!(text.bytes().all(|byte| byte.is_ascii_hexdigit()));
            assert!(text.len() <= super::super::extract::MAX_VALUE_BYTES);
            assert_eq!(Cursor::decode(&text).expect("a cursor"), issued);
        }
    }

    #[test]
    fn a_cursor_that_was_cut_or_edited_is_refused() {
        let text = cursor(50).encode();
        let mut edited: Vec<String> = vec![
            String::new(),
            "zz".to_owned(),
            "abc".to_owned(),
            text[..text.len() - 2].to_owned(),
            format!("{text}00"),
            text.to_uppercase(),
            hex(b"c1.x.y.0.z"),
            hex(b"../../etc/passwd"),
        ];
        // Every single character changed in turn: none passes.
        for position in 0..text.len() {
            let mut bytes = text.clone().into_bytes();
            bytes[position] = if bytes[position] == b'0' { b'1' } else { b'0' };
            edited.push(String::from_utf8(bytes).expect("ASCII"));
        }
        // The position moved, the check sum kept.
        let plain = unhex(&text).expect("hexadecimal");
        edited.push(hex(plain.replace(".50.", ".5000.").as_bytes()));
        edited.push(hex(plain.replace(".50.", ".050.").as_bytes()));
        for cursor in edited {
            let problem = Cursor::decode(&cursor).expect_err(&cursor);
            assert_eq!(problem.status(), 400);
            assert!(problem.body().contains(r#""parameter":"cursor""#));
            assert!(cursor.len() < 8 || !problem.body().contains(&cursor));
        }
    }

    #[test]
    fn two_lists_have_two_digests() {
        assert_ne!(list_digest("a"), list_digest("b"));
        assert_eq!(list_digest("a"), list_digest("a"));
        assert_eq!(list_digest("a").len(), DIGEST_CHARS);
    }
}

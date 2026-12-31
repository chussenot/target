//! Text of a file nobody checked, as a message repeats it.

/// The most bytes of one text as it is written: 64 characters of four bytes. Only escapes, longer
/// than what they stand for, and texts of more than 64 characters reach it.
const MOST_BYTES: usize = 256;

/// `text` on one line, with nothing invisible, and cut when long: at most `most` characters of
/// it, and at most 256 bytes once escaped. No escape is cut in two.
#[must_use]
pub fn shown(text: &str, most: usize) -> String {
    let mut shown = String::new();
    for (index, character) in text.chars().enumerate() {
        let escaped = character.escape_debug();
        let bytes: usize = escaped.clone().map(char::len_utf8).sum();
        if index == most || shown.len() + bytes > MOST_BYTES {
            shown.push('…');
            break;
        }
        shown.extend(escaped);
    }
    shown
}

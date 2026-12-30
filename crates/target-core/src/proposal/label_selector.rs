//! Whether a text is a label selector, as Kubernetes reads one
//! (`k8s.io/apimachinery/pkg/labels`, `Parse`): requirements separated by commas, each one
//! `key`, `!key`, `key=value`, `key==value`, `key!=value`, `key in (a, b)`,
//! `key notin (a, b)`, `key>1` or `key<1`.
//!
//! One difference: a text with no requirement, which Kubernetes reads as every object, is not
//! a selector here.

/// The most characters of a label value, and of the name of a label key.
const MAX_NAME: usize = 63;

/// The most characters of the prefix of a label key.
const MAX_PREFIX: usize = 253;

#[derive(Debug, Clone, Copy, PartialEq, Eq)]
enum Token<'a> {
    Word(&'a str),
    Symbol(&'a str),
}

/// The tokens of a text. A word ends at a space or at a symbol.
fn tokens(text: &str) -> Vec<Token<'_>> {
    const SYMBOLS: [&str; 9] = ["==", "!=", "=", "!", "(", ")", ",", ">", "<"];
    let is_space = |c: char| matches!(c, ' ' | '\t' | '\r' | '\n');
    let mut tokens = Vec::new();
    let mut rest = text.trim_start_matches(is_space);
    while !rest.is_empty() {
        let symbol = SYMBOLS.into_iter().find(|symbol| rest.starts_with(symbol));
        let length = symbol.map_or_else(
            || {
                rest.find(|c: char| is_space(c) || "=!(),><".contains(c))
                    .unwrap_or(rest.len())
            },
            str::len,
        );
        let (token, after) = rest.split_at(length);
        tokens.push(if symbol.is_some() {
            Token::Symbol(token)
        } else {
            Token::Word(token)
        });
        rest = after.trim_start_matches(is_space);
    }
    tokens
}

/// Whether `text` is a valid label selector.
pub(super) fn is_label_selector(text: &str) -> bool {
    let tokens = tokens(text);
    let mut depth = 0_usize;
    // A comma between parentheses separates two values, not two requirements.
    let requirements = tokens.split(|token| {
        match token {
            Token::Symbol("(") => depth += 1,
            Token::Symbol(")") => depth = depth.saturating_sub(1),
            _ => {}
        }
        depth == 0 && *token == Token::Symbol(",")
    });
    requirements.into_iter().all(is_requirement)
}

fn is_requirement(tokens: &[Token<'_>]) -> bool {
    use Token::{Symbol, Word};
    match tokens {
        [Word(key)] | [Symbol("!"), Word(key)] | [Word(key), Symbol("=" | "==" | "!=")] => {
            is_key(key)
        }
        [Word(key), Symbol("=" | "==" | "!="), Word(value)] => is_key(key) && is_value(value),
        [Word(key), Symbol(">" | "<"), Word(value)] => {
            is_key(key) && is_value(value) && value.parse::<i64>().is_ok()
        }
        [
            Word(key),
            Word("in" | "notin"),
            Symbol("("),
            values @ ..,
            Symbol(")"),
        ] => {
            is_key(key)
                && !values.is_empty()
                && values
                    .split(|token| *token == Symbol(","))
                    .all(|value| match value {
                        [] => true,
                        [Word(value)] => is_value(value),
                        _ => false,
                    })
        }
        _ => false,
    }
}

/// Whether `text` is one `key=value` with neither side empty, as written: the one form the
/// Litmus export takes (`docs/explanation/decisions/0023-inert-export-without-owner-opt-in.md`).
pub(super) fn is_one_equality(text: &str) -> bool {
    text.split_once('=')
        .is_some_and(|(key, value)| is_key(key) && !value.is_empty() && is_value(value))
}

/// A label key: a name, or a DNS subdomain, a `/` and a name.
fn is_key(key: &str) -> bool {
    match key.split_once('/') {
        None => is_name(key),
        Some((prefix, name)) => is_subdomain(prefix) && is_name(name),
    }
}

fn is_name(name: &str) -> bool {
    name.len() <= MAX_NAME
        && is_enclosed(name, |b| b.is_ascii_alphanumeric())
        && name
            .bytes()
            .all(|b| b.is_ascii_alphanumeric() || matches!(b, b'-' | b'_' | b'.'))
}

/// A label value: empty, or what a name is.
fn is_value(value: &str) -> bool {
    value.is_empty() || is_name(value)
}

fn is_subdomain(prefix: &str) -> bool {
    let in_a_label = |b: u8| b.is_ascii_lowercase() || b.is_ascii_digit();
    prefix.len() <= MAX_PREFIX
        && prefix.split('.').all(|label| {
            is_enclosed(label, in_a_label) && label.bytes().all(|b| in_a_label(b) || b == b'-')
        })
}

/// Whether the first and the last byte of a text, which is not empty, are what `end` says.
fn is_enclosed(text: &str, end: impl Fn(u8) -> bool) -> bool {
    matches!((text.bytes().next(), text.bytes().last()), (Some(first), Some(last)) if end(first) && end(last))
}

#[cfg(test)]
mod tests {
    use super::{is_label_selector, is_one_equality};

    #[test]
    fn every_form_kubernetes_reads_is_a_label_selector() {
        for text in [
            "app=a",
            "app==a",
            "app!=a",
            "app=",
            "app",
            "!app",
            "app=in",
            "app = a , tier = web",
            "app=a,tier in (web,api)",
            "app in (hub-set, hub-set-canary)",
            "app notin (a,)",
            "replicas>1",
            "replicas < 3",
            "backstage.io/kubernetes-id=One_2.x",
        ] {
            assert!(is_label_selector(text), "{text}");
        }
    }

    #[test]
    fn any_other_text_is_not() {
        let long = format!("app={}", "a".repeat(64));
        for text in [
            "",
            "  ",
            "app=hub invalid!",
            "app=a,",
            ",app=a",
            "app=a=b",
            "app=a/b",
            "=a",
            "app in a",
            "app in ()",
            "app in (a",
            "app in (a b)",
            "app in ((a))",
            "app in (a))",
            "app)",
            "app>many",
            "-app=a",
            "app=a-",
            "Backstage.io/id=a",
            "a/b/c=d",
            "/app=a",
            "!app=a",
            "app=é",
            "app={{ .Values.app }}",
            &long,
        ] {
            assert!(!is_label_selector(text), "{text}");
        }
    }

    #[test]
    fn one_equality_is_one_key_and_one_value_as_written() {
        for text in ["app=a", "backstage.io/kubernetes-id=a"] {
            assert!(is_one_equality(text), "{text}");
        }
        for text in [
            "app = a",
            " app=a",
            "app=",
            "app==a",
            "app!=a",
            "app",
            "!app",
            "app=a,tier=b",
            "app in (a)",
            "",
        ] {
            assert!(!is_one_equality(text), "{text}");
        }
    }
}

//! The form of the label selector of a proposal
//! (`docs/explanation/decisions/0023-inert-export-without-owner-opt-in.md`): Litmus takes each
//! part of a comma-separated selector for a selector of its own and unites the pods, so the
//! export takes one `key=value` and nothing else.

use std::fmt;

use target_proposal::label_selector::is_one_equality;

/// A form of selector the export refuses.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum SelectorForm {
    /// `a=b,c=d`.
    SeveralRequirements,
    /// `key in (a, b)`, `key notin (a, b)`.
    SetBased,
    /// `key!=value`.
    Inequality,
    /// `key==value`.
    DoubleEquals,
    /// `!key`.
    Absence,
    /// `key`.
    KeyAlone,
    /// `=value`.
    EmptyKey,
    /// `key=`.
    EmptyValue,
    /// No text at all.
    Empty,
    /// More than one `=`, or a key or a value that is no label for Kubernetes: a character it does
    /// not take, a space among them, one it does not take at an end, or too many of them.
    NotALabel,
}

impl fmt::Display for SelectorForm {
    fn fmt(&self, f: &mut fmt::Formatter<'_>) -> fmt::Result {
        f.write_str(match self {
            Self::SeveralRequirements => {
                "several requirements, and Litmus would select the pods that match either \
                 requirement"
            }
            Self::SetBased => "a set-based requirement, `key in (...)` or `key notin (...)`",
            Self::Inequality => "an inequality, `key!=value`",
            Self::DoubleEquals => "a double equals, `key==value`",
            Self::Absence => "the absence of a key, `!key`",
            Self::KeyAlone => "a key alone",
            Self::EmptyKey => "an empty key, `=value`",
            Self::EmptyValue => "an empty value, `key=`",
            Self::Empty => "no requirement",
            Self::NotALabel => {
                "a text that is not one label key, one `=` and one label value, as Kubernetes \
                 takes them"
            }
        })
    }
}

/// The form of a selector, unless it is one `key=value` with neither side empty, each a label
/// Kubernetes takes.
pub(crate) fn refused_form(selector: &str) -> Option<SelectorForm> {
    let selector_text = selector.trim();
    if selector_text.is_empty() {
        return Some(SelectorForm::Empty);
    }
    if has_top_level_comma(selector_text) {
        return Some(SelectorForm::SeveralRequirements);
    }
    if selector_text.contains(['(', ')']) {
        return Some(SelectorForm::SetBased);
    }
    if selector_text.contains("!=") {
        return Some(SelectorForm::Inequality);
    }
    if selector_text.contains("==") {
        return Some(SelectorForm::DoubleEquals);
    }
    if selector_text.starts_with('!') {
        return Some(SelectorForm::Absence);
    }
    let Some((key, value)) = selector_text.split_once('=') else {
        return Some(SelectorForm::KeyAlone);
    };
    if key.trim().is_empty() {
        return Some(SelectorForm::EmptyKey);
    }
    if value.trim().is_empty() {
        return Some(SelectorForm::EmptyValue);
    }
    // On the text as written, which is what Litmus is given.
    (!is_one_equality(selector)).then_some(SelectorForm::NotALabel)
}

/// A comma between two requirements, and not between two values of a set.
fn has_top_level_comma(selector: &str) -> bool {
    let mut depth = 0_usize;
    for character in selector.chars() {
        match character {
            '(' => depth += 1,
            ')' => depth = depth.saturating_sub(1),
            ',' if depth == 0 => return true,
            _ => {}
        }
    }
    false
}

#[cfg(test)]
mod tests {
    use super::{SelectorForm, refused_form};

    #[test]
    fn one_key_and_one_value_are_accepted() {
        for selector in [
            "app=hub-selector",
            "backstage.io/kubernetes-id=hub_id.workload",
            "a=1",
        ] {
            assert_eq!(refused_form(selector), None, "{selector}");
        }
    }

    #[test]
    fn every_other_form_is_named() {
        for (selector, form) in [
            ("app=a,tier=web", SelectorForm::SeveralRequirements),
            ("app in (a, b),tier=web", SelectorForm::SeveralRequirements),
            ("app=a,", SelectorForm::SeveralRequirements),
            ("app in (a, b)", SelectorForm::SetBased),
            ("app notin (a)", SelectorForm::SetBased),
            ("app!=a", SelectorForm::Inequality),
            ("app==a", SelectorForm::DoubleEquals),
            ("!app", SelectorForm::Absence),
            ("app", SelectorForm::KeyAlone),
            ("=a", SelectorForm::EmptyKey),
            (" =a", SelectorForm::EmptyKey),
            ("app=", SelectorForm::EmptyValue),
            ("app= ", SelectorForm::EmptyValue),
            ("", SelectorForm::Empty),
            (" ", SelectorForm::Empty),
            ("app=a=b", SelectorForm::NotALabel),
            ("app=hub invalid!", SelectorForm::NotALabel),
            ("app = a", SelectorForm::NotALabel),
            (" app=a", SelectorForm::NotALabel),
            ("app=a\n", SelectorForm::NotALabel),
            ("app=a/b", SelectorForm::NotALabel),
            ("app=a-", SelectorForm::NotALabel),
            ("-app=a", SelectorForm::NotALabel),
            ("a/b/c=d", SelectorForm::NotALabel),
        ] {
            assert_eq!(refused_form(selector), Some(form), "{selector:?}");
        }
    }
}

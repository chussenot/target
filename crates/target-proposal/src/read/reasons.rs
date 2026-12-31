//! The list of what is wrong with one document, with an end: a file nobody checked can hold a
//! defect every few bytes.

use super::{Problem, Reason};

/// The most reasons given for one document. When it has more, one last entry says so,
/// [`Problem::More`].
pub const MAX_REASONS: usize = 100;

/// The reasons found so far. It takes one more than it gives, which says that there are more:
/// from there on it is full, and whoever looks for defects stops.
#[derive(Debug, Default)]
pub(crate) struct Reasons {
    found: Vec<Reason>,
    full: bool,
    another_fault: bool,
}

impl Reasons {
    /// An empty list. Of `another_fault` it takes the kind alone: another fault has other
    /// parameters, and what is wrong is the fault.
    pub(super) fn beside_the_fault(another_fault: bool) -> Self {
        Self {
            another_fault,
            ..Self::default()
        }
    }

    /// Takes a reason, unless the list is full.
    pub(crate) fn push(&mut self, reason: Reason) {
        if self.another_fault && reason.field.starts_with("fault.") && reason.field != "fault.kind"
        {
            return;
        }
        if self.found.len() < MAX_REASONS {
            self.found.push(reason);
        } else {
            self.full = true;
        }
    }

    /// Whether there are more reasons than are given.
    pub(crate) const fn is_full(&self) -> bool {
        self.full
    }

    pub(crate) const fn is_empty(&self) -> bool {
        self.found.is_empty()
    }

    pub(crate) const fn len(&self) -> usize {
        self.found.len()
    }

    pub(crate) fn iter(&self) -> std::slice::Iter<'_, Reason> {
        self.found.iter()
    }

    /// The reasons as a caller gets them, with the last entry when there are more.
    pub(crate) fn given(mut self) -> Vec<Reason> {
        if self.full {
            self.found.push(Reason {
                field: String::new(),
                problem: Problem::More,
            });
        }
        self.found
    }
}

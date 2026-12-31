//! What a Litmus probe is for. The role is in the name of the probe, because the `ChaosResult`
//! gives back a name and a verdict and nothing else, and the reading of a result needs it
//! (`docs/explanation/decisions/0027-http-probes-get-only.md`).

use target_proposal::{HYPOTHESIS_PREFIX, PRECONDITION_PREFIX};

/// The two Litmus probes of one probe of a proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ProbeRole {
    /// Checked once before the fault: the target answers before anything is deleted.
    Precondition,
    /// Checked through the fault and the recovery: the target keeps answering.
    Hypothesis,
}

impl ProbeRole {
    pub(crate) const ALL: [Self; 2] = [Self::Precondition, Self::Hypothesis];

    const fn prefix(self) -> &'static str {
        match self {
            Self::Precondition => PRECONDITION_PREFIX,
            Self::Hypothesis => HYPOTHESIS_PREFIX,
        }
    }

    /// The name of the Litmus probe with this role, for a probe of a proposal.
    #[must_use]
    pub fn litmus_name(self, probe: &str) -> String {
        format!("{}{probe}", self.prefix())
    }

    /// The role of a Litmus probe and the name of the probe of the proposal it comes from, or
    /// nothing when the export wrote no such name.
    #[must_use]
    pub fn read(litmus_name: &str) -> Option<(Self, &str)> {
        Self::ALL.into_iter().find_map(|role| {
            litmus_name
                .strip_prefix(role.prefix())
                .map(|probe| (role, probe))
        })
    }
}

#[cfg(test)]
mod tests {
    use super::ProbeRole;

    #[test]
    fn the_role_reads_back_from_the_name() {
        for probe in ["hub-selector", "pre-hub", "hyp-pre-hub", "é", ""] {
            for role in ProbeRole::ALL {
                assert_eq!(
                    ProbeRole::read(&role.litmus_name(probe)),
                    Some((role, probe))
                );
            }
        }
    }

    #[test]
    fn another_name_has_no_role() {
        for name in ["hub-selector", "PRE-hub", "pre", "xpre-hub", ""] {
            assert_eq!(ProbeRole::read(name), None, "{name}");
        }
    }
}

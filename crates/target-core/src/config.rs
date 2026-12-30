//! Analysis configuration: what an analysis is told beside the snapshot. It is never part
//! of a snapshot or of its id, and every output prints it (`docs/explanation/architecture.md` §4).

use std::collections::BTreeSet;

/// The component types excluded when none is configured (brief §3.2).
pub const DEFAULT_EXCLUDED_TYPES: [&str; 1] = ["library"];

/// The default of `p`, the top percent of a rank-based label.
pub const DEFAULT_TOP_PERCENT: u32 = 5;

/// The default of every floor: fan-in, fan-out, transit, potential SPOF and `separated`.
pub const DEFAULT_FLOOR: u64 = 5;

/// The largest value of `p`.
pub const MAX_TOP_PERCENT: u32 = 100;

/// The thresholds of the labels (spec `graph-analytics`, "Label evidence and thresholds";
/// `docs/explanation/decisions/0012-ranking-without-score.md`).
///
/// A rank-based label needs both a rank within the top `p` percent of its population and a
/// value at least its floor: rank alone or floor alone never gives a label.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub struct Thresholds {
    /// `p`: a rank is in the top `p` percent when it is at most
    /// `max(1, ceil(p × population / 100))`. Read as at most [`MAX_TOP_PERCENT`].
    pub top_percent: u32,
    /// The least `direct` fan-in of a `fan-in-hub`.
    pub fan_in_floor: u64,
    /// The least `direct` fan-out of a `fan-out-hub`.
    pub fan_out_floor: u64,
    /// The least betweenness, before normalization, of a `transit-point`, node or edge.
    pub transit_floor: u64,
    /// The least blast radius count of a `potential-spof`.
    pub potential_spof_floor: u64,
    /// `s`: the least `separated` of a `cluster-coupling`
    /// (`docs/explanation/decisions/0015-coupling-labels.md`).
    pub separated_floor: u64,
}

impl Thresholds {
    /// The last rank inside the top `p` percent of a population of `population` members:
    /// `max(1, ceil(p × population / 100))`.
    #[must_use]
    pub fn top_rank(&self, population: usize) -> usize {
        let percent = self.top_percent.min(MAX_TOP_PERCENT) as usize;
        // `percent ≤ 100`: the product overflows for no population a machine can hold.
        population
            .saturating_mul(percent)
            .div_ceil(MAX_TOP_PERCENT as usize)
            .max(1)
    }
}

impl Default for Thresholds {
    fn default() -> Self {
        Self {
            top_percent: DEFAULT_TOP_PERCENT,
            fan_in_floor: DEFAULT_FLOOR,
            fan_out_floor: DEFAULT_FLOOR,
            transit_floor: DEFAULT_FLOOR,
            potential_spof_floor: DEFAULT_FLOOR,
            separated_floor: DEFAULT_FLOOR,
        }
    }
}

/// The configuration of an analysis.
#[derive(Debug, Clone, PartialEq, Eq)]
pub struct AnalysisConfig {
    /// The component types the type filter excludes. Exact type names: `library` does not
    /// match `web-library`.
    pub excluded_types: BTreeSet<String>,
    /// The thresholds of the labels.
    pub thresholds: Thresholds,
    /// The entities the operator marks as platform entities, as node ids
    /// (`docs/explanation/decisions/0012-ranking-without-score.md`). A marked entity is shown with a badge and
    /// can be filtered in or out; marking changes no metric, no rank, no label and no order.
    pub platform_entities: BTreeSet<String>,
}

impl AnalysisConfig {
    /// A configuration that excludes the given component types, and those only, with the
    /// default thresholds and no platform entity.
    #[must_use]
    pub fn excluding<I, S>(types: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: Into<String>,
    {
        Self {
            excluded_types: types.into_iter().map(Into::into).collect(),
            thresholds: Thresholds::default(),
            platform_entities: BTreeSet::new(),
        }
    }

    /// The same configuration with these thresholds.
    #[must_use]
    pub fn with_thresholds(mut self, thresholds: Thresholds) -> Self {
        self.thresholds = thresholds;
        self
    }

    /// The same configuration with these platform entities, and those only. A ref is read
    /// as a node id: in lower case.
    #[must_use]
    pub fn with_platform_entities<I, S>(mut self, entities: I) -> Self
    where
        I: IntoIterator<Item = S>,
        S: AsRef<str>,
    {
        self.platform_entities = entities
            .into_iter()
            .map(|entity| entity.as_ref().to_lowercase())
            .collect();
        self
    }
}

impl Default for AnalysisConfig {
    fn default() -> Self {
        Self::excluding(DEFAULT_EXCLUDED_TYPES)
    }
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_defaults_are_those_of_the_spec() {
        let config = AnalysisConfig::default();
        assert_eq!(
            config.excluded_types.iter().collect::<Vec<_>>(),
            ["library"]
        );
        assert_eq!(
            config.thresholds,
            Thresholds {
                top_percent: 5,
                fan_in_floor: 5,
                fan_out_floor: 5,
                transit_floor: 5,
                potential_spof_floor: 5,
                separated_floor: 5,
            }
        );
        assert!(config.platform_entities.is_empty());
    }

    #[test]
    fn the_top_rank_is_at_least_one_and_rounds_up() {
        let at = |top_percent: u32, population: usize| {
            Thresholds {
                top_percent,
                ..Thresholds::default()
            }
            .top_rank(population)
        };
        assert_eq!(at(5, 0), 1);
        assert_eq!(at(5, 10), 1);
        assert_eq!(at(5, 20), 1);
        assert_eq!(at(5, 21), 2);
        assert_eq!(at(5, 100), 5);
        assert_eq!(at(0, 100), 1);
        assert_eq!(at(100, 7), 7);
        assert_eq!(at(250, 7), 7);
    }

    #[test]
    fn a_platform_ref_is_read_as_a_node_id() {
        let config = AnalysisConfig::default().with_platform_entities(["Resource:default/DB"]);
        assert!(config.platform_entities.contains("resource:default/db"));
    }
}

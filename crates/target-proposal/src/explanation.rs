//! The sentences of the explanation of a result. The adapter picks them, and a reader of a result
//! file takes no other: whoever is shown the file is shown them as the words of TARGET.
//!
//! **A sentence that was written once stays in [`is_line`]**, whatever replaces it: the files that
//! hold it are kept, and still read.

use crate::result::Reading;

/// Why, when Litmus says that the experiment ended with an error.
pub const ENDED_WITH_AN_ERROR: &str = "The experiment itself ended with an error.";
/// Why, for a verdict of the run that is none of Litmus 3.33.0.
pub const UNKNOWN_VERDICT: &str = "TARGET does not know the verdict Litmus gave.";
/// Why, for a probe of nobody.
pub const UNKNOWN_PROBE: &str = "The run has a probe that the package does not have.";
/// Why, for a probe that is not judged yet.
pub const PROBE_AWAITED: &str = "A probe has no verdict yet.";
/// Why, for a verdict of a probe that is none of Litmus 3.33.0.
pub const UNKNOWN_PROBE_VERDICT: &str = "TARGET does not know the verdict Litmus gave for a probe.";
/// Why, for a probe that is there twice.
pub const REPEATED_PROBE: &str = "The run gives a probe more than once.";
/// Why, for a probe that is not there.
pub const MISSING_PROBE: &str = "The run does not give every probe of the package.";
/// Why, when the target did not answer to begin with.
pub const PRECONDITION_FAILED: &str =
    "A precondition failed: the target was not answering before the fault.";
/// Why, for a run somebody stopped.
pub const STOPPED_FROM_OUTSIDE: &str = "The run was stopped, and no probe had failed.";
/// Why, for what no row of the table names.
pub const NO_COMBINATION: &str =
    "The verdict and the probes are not a combination that TARGET reads.";
/// Why a run supports the hypothesis.
pub const EVERY_PROBE_PASSED: &str =
    "Every probe passed, from before the first deletion to the end of the run.";
/// Why a run contradicts the hypothesis.
pub const HYPOTHESIS_FAILED: &str =
    "A hypothesis probe failed during the run, after its precondition had passed.";
/// The limit of a reading that contradicts.
pub const ORDER_NOT_SHOWN: &str = "The ChaosResult does not show whether the hypothesis probe \
                                   failed before or after the first deletion.";
/// The limit of a reading that supports.
pub const PODS_NOT_SHOWN: &str = "The file does not show how many pods served the target, nor a \
                                  check that was missed or passed at a later attempt: one pod \
                                  replaced in time gives the same result.";
/// That no workload was selected.
pub const NOTHING_DELETED: &str = "Nothing was deleted: the ChaosResult names no target.";
/// What a person has to do with the workloads.
pub const WORKLOADS_TO_CHECK: &str = "A person has to check that the workloads Litmus says it \
                                      selected are the one of the proposal: its selector gives no \
                                      name to compare with.";
/// That the list of the workloads was cut, at [`crate::MAX_RUN_WORKLOADS`].
pub const MORE_WORKLOADS: &str = "Litmus says it selected more workloads than the 20 listed.";

/// The first line of every explanation: the reading, and how much was observed.
#[must_use]
pub fn outcome(reading: Reading) -> &'static str {
    match reading {
        Reading::Supports => {
            "The outcome supports the hypothesis. It was observed once, in one environment."
        }
        Reading::Contradicts => {
            "The outcome contradicts the hypothesis. It was observed once, in one environment."
        }
        Reading::Inconclusive => {
            "The outcome is inconclusive for the hypothesis. It was observed once, in one \
             environment."
        }
    }
}

/// Whether a text is a line that follows the first one in a result of this reading, of today or of
/// an older version.
#[must_use]
pub fn is_line(reading: Reading, text: &str) -> bool {
    let of_the_reading: &[&str] = match reading {
        Reading::Supports => &[EVERY_PROBE_PASSED, PODS_NOT_SHOWN],
        Reading::Contradicts => &[HYPOTHESIS_FAILED, ORDER_NOT_SHOWN],
        Reading::Inconclusive => &[
            ENDED_WITH_AN_ERROR,
            UNKNOWN_VERDICT,
            UNKNOWN_PROBE,
            PROBE_AWAITED,
            UNKNOWN_PROBE_VERDICT,
            REPEATED_PROBE,
            MISSING_PROBE,
            PRECONDITION_FAILED,
            STOPPED_FROM_OUTSIDE,
            NO_COMBINATION,
            NOTHING_DELETED,
        ],
    };
    of_the_reading.contains(&text) || [WORKLOADS_TO_CHECK, MORE_WORKLOADS].contains(&text)
}

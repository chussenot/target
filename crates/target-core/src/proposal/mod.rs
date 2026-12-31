//! Generation: the draft of an experiment proposal for one labelled target, or a typed refusal
//! (spec `proposal-generation`; `docs/explanation/architecture.md` §12).
//!
//! A draft is read from the dossier of the target, from the Kubernetes annotations of the
//! catalog entity kept with the snapshot, and from nothing else: the same snapshot file, tool
//! version and analysis configuration give the same draft. Nothing here is written anywhere,
//! and no document that existed before gains a word about proposals.
//!
//! [`compare_origin`] is the other direction: whether the label a stored proposal comes from is
//! still what the served snapshot gives (spec `execution-results`, "Origin comparison").

mod comparison;
mod decision;
mod draft;
mod hints;
mod label_selector;
mod origin;
mod probe;

#[cfg(test)]
mod tests;

pub use comparison::{HINTS_NOT_COMPARED, compare_origin};
pub use decision::{Decision, DecisionError, DraftBasis, decide, is_edge_id};
pub use draft::{LITMUS_VERSION, answer, report};
pub use hints::{RULE_CLUSTER, RULE_ENTITY_NAME, WorkloadHints, workload_hints};
pub use origin::{OriginError, origin, target_label};
pub use probe::PROBE_URL;

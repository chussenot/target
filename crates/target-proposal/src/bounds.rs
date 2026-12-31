//! The bounds of a value the types do not say: written once, for validation and for the JSON
//! Schema of the contract.

/// The bounds of the duration of a fault, in seconds. With the least interval, at most 60
/// rounds of deletion in one run
/// (`docs/explanation/decisions/0023-inert-export-without-owner-opt-in.md`).
pub(crate) const DURATION_SECONDS: (u16, u16) = (10, 600);

/// The bounds of the interval between two rounds, in seconds. Validation asks more: at most the
/// duration, which a JSON Schema cannot say.
pub(crate) const INTERVAL_SECONDS: (u16, u16) = (10, DURATION_SECONDS.1);

/// The bounds of a share of the pods, in percents: some, and below all.
pub(crate) const PERCENT: (u8, u8) = (1, 99);

/// The bounds of the status of an HTTP answer.
pub(crate) const STATUS: (u16, u16) = (100, 599);

/// The bounds of a time that cannot be zero, in seconds.
pub(crate) const SOME_SECONDS: (u16, u16) = (1, u16::MAX);

/// The bounds of the number of attempts of a probe.
pub(crate) const ATTEMPTS: (u8, u8) = (1, u8::MAX);

/// The most probes of a proposal. Each is two of Litmus, checked against one target through the
/// whole run: a question asked with more is another question.
pub(crate) const MAX_PROBES: usize = 20;

/// The URLs a probe can have, for the JSON Schema. Validation judges a URL in code, to say what
/// is wrong with it: a test holds the two together.
pub(crate) const URL_PATTERN: &str =
    r"^(?![\s\S]*\{\{)[Hh][Tt][Tt][Pp][Ss]?://[^/?#@:][^/?#@]*(/[^?#]*)?$";

/// A SHA-256 in lower-case hexadecimal, for the JSON Schema of a result. Validation judges it in
/// code: a test holds the two together.
pub(crate) const DIGEST_PATTERN: &str = "^[0-9a-f]{64}$";

/// The kind of a workload a run selected, as the JSON Schema of a result states it.
pub(crate) const KIND_PATTERN: &str = "^[A-Za-z]{1,63}$";

/// A DNS-1123 subdomain, as the JSON Schema of a result states it beside its length.
pub(crate) const SUBDOMAIN_PATTERN: &str =
    r"^[a-z0-9]([-a-z0-9]*[a-z0-9])?(\.[a-z0-9]([-a-z0-9]*[a-z0-9])?)*$";

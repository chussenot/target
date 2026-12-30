//! The rules of what a proposal asks for: its id, its hypothesis, its fault and its probes.
//!
//! A bound written here is written again in the JSON Schema of the contract (ADR 0019).

use std::collections::BTreeSet;

use crate::contract::{Fault, FaultScope, Hypothesis, Probe, Proposal, Validation};
use crate::read::{Problem, Reason, shown};

/// The bounds of the duration of a fault, in seconds, and the shortest interval between two
/// rounds: at most 60 rounds of deletion in one run
/// (`docs/explanation/decisions/0023-inert-export-without-owner-opt-in.md`).
const DURATION_SECONDS: (u16, u16) = (10, 600);
const MIN_INTERVAL_SECONDS: u16 = 10;

const SAFETY_BOUND: &str = "whole seconds, and a safety bound: the duration and the interval \
                            together allow at most 60 rounds of deletion in one run";

/// The longest scheme a refusal names. A longer text before `://` is something else.
const MAX_SCHEME: usize = 16;

/// Every rule the document breaks, in the order of the contract.
pub(super) fn broken(proposal: &Proposal) -> Vec<Reason> {
    let mut reasons = Reasons(Vec::new());
    let expected = proposal.expected_id();
    if proposal.id != expected {
        reasons.add("id", Problem::WrongId { expected });
    }
    hypothesis(&proposal.hypothesis, &mut reasons);
    fault(&proposal.fault, &mut reasons);
    validation(&proposal.validation, &mut reasons);
    reasons.0
}

struct Reasons(Vec<Reason>);

impl Reasons {
    fn add(&mut self, field: impl Into<String>, problem: Problem) {
        self.0.push(Reason {
            field: field.into(),
            problem,
        });
    }

    fn bound(
        &mut self,
        field: impl Into<String>,
        value: u16,
        (least, most): (u16, u16),
        why: &'static str,
    ) {
        if !(least..=most).contains(&value) {
            self.add(field, Problem::OutOfBounds { least, most, why });
        }
    }
}

fn hypothesis(hypothesis: &Hypothesis, reasons: &mut Reasons) {
    for (field, observations) in [
        ("hypothesis.supportedBy", &hypothesis.supported_by),
        ("hypothesis.contradictedBy", &hypothesis.contradicted_by),
    ] {
        if observations.is_empty() {
            let what = "observation";
            reasons.add(field, Problem::Nothing { what });
        }
    }
}

fn fault(fault: &Fault, reasons: &mut Reasons) {
    if let FaultScope::Percent { percent } = fault.scope {
        reasons.bound(
            "fault.scope.percent",
            percent.into(),
            (1, 99),
            "whole percents, and a share must stay below all pods",
        );
    }
    let duration = fault.duration_seconds;
    reasons.bound(
        "fault.durationSeconds",
        duration,
        DURATION_SECONDS,
        SAFETY_BOUND,
    );
    // Up to the duration, or to the nearest one the contract takes.
    let longest = duration.clamp(DURATION_SECONDS.0, DURATION_SECONDS.1);
    reasons.bound(
        "fault.intervalSeconds",
        fault.interval_seconds,
        (MIN_INTERVAL_SECONDS, longest),
        SAFETY_BOUND,
    );
}

fn validation(validation: &Validation, reasons: &mut Reasons) {
    let mut names = BTreeSet::new();
    for (index, probe) in validation.probes.iter().enumerate() {
        let path = format!("validation.probes[{index}]");
        if !names.insert(probe.name.as_str()) {
            reasons.add(format!("{path}.name"), Problem::RepeatedName);
        }
        if let Some(url) = &probe.url {
            for problem in url_problems(url) {
                reasons.add(format!("{path}.url"), problem);
            }
        }
        numbers(probe, &path, reasons);
    }
    reasons.bound(
        "validation.recovery.withinSeconds",
        validation.recovery.within_seconds,
        (1, u16::MAX),
        "whole seconds, for the pods to be running again",
    );
}

fn numbers(probe: &Probe, path: &str, reasons: &mut Reasons) {
    reasons.bound(
        format!("{path}.expectedStatus"),
        probe.expected_status,
        (100, 599),
        "the status of an HTTP answer",
    );
    for (field, value) in [
        ("timeoutSeconds", probe.timeout_seconds),
        ("intervalSeconds", probe.interval_seconds),
    ] {
        reasons.bound(
            format!("{path}.{field}"),
            value,
            (1, u16::MAX),
            "whole seconds, and a request takes some",
        );
    }
    reasons.bound(
        format!("{path}.attempts"),
        probe.attempts.into(),
        (1, u8::MAX.into()),
        "a probe that is never tried observes nothing",
    );
}

/// What is wrong with the URL of a probe
/// (`docs/explanation/decisions/0027-http-probes-get-only.md`). Of the URL itself, a problem
/// keeps the scheme and nothing else: a password sits where a host is expected as soon as the
/// URL is mistyped, and a token in its query.
fn url_problems(url: &str) -> Vec<Problem> {
    let mut problems = Vec::new();
    match url
        .split_once("://")
        .filter(|(scheme, _)| is_scheme(scheme))
    {
        None => problems.push(Problem::NoScheme),
        Some((scheme, rest)) => {
            if !["http", "https"]
                .iter()
                .any(|known| scheme.eq_ignore_ascii_case(known))
            {
                problems.push(Problem::Scheme {
                    found: shown(scheme),
                });
            }
            // The reader of a URL in Go, which Litmus is written in, ends the authority at
            // these three and not at a backslash.
            let authority = rest.split(['/', '?', '#']).next().unwrap_or_default();
            let host = authority.rsplit_once('@').map_or(authority, |(_, host)| {
                problems.push(Problem::UserInformation);
                host
            });
            if host.is_empty() || host.starts_with(':') {
                problems.push(Problem::NoHost);
            }
        }
    }
    let before_fragment = url.split('#').next().unwrap_or_default();
    if before_fragment.contains('?') {
        problems.push(Problem::Query);
    }
    if before_fragment.len() < url.len() {
        problems.push(Problem::Fragment);
    }
    if url.contains("{{") {
        problems.push(Problem::Template);
    }
    problems
}

/// Whether the text before `://` is the scheme of a URL (RFC 3986 §3.1), and a short one.
fn is_scheme(text: &str) -> bool {
    text.len() <= MAX_SCHEME
        && text.starts_with(|first: char| first.is_ascii_alphabetic())
        && text
            .chars()
            .all(|c| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'))
}

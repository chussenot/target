//! The result of a run somebody else executed: an exported `ChaosResult` in, the result document
//! of the contract out (`docs/explanation/decisions/0025-results-come-in-by-file.md`).
//!
//! The files are untrusted. No path in them is opened, no URL of theirs is copied, and a refusal
//! quotes a name of theirs on one line, cut when long.

use target_proposal::canonical_json::{CanonicalJsonError, sha256_hex};
use target_proposal::{
    ApiVersion, ExperimentResult, MAX_RUN_WORKLOADS, OriginalFile, ProbeOutcome, Proposal,
    ReadError, ResultKind, RunTime, untrusted_json, untrusted_yaml,
};

use crate::engine::{DIGEST_PREFIX, engine_name};
use crate::probe_role::ProbeRole;
use crate::refusal::shown;

mod exported;
mod reading;

use exported::{ChaosEngine, ChaosResult};
use reading::Package;

/// The experiment of every package.
const EXPERIMENT: &str = "pod-delete";

/// The verdict of a run that goes on.
const AWAITED: &str = "Awaited";

/// A file somebody exported from a cluster: read as JSON when its name ends in `.json`, as YAML
/// otherwise.
#[derive(Debug, Clone, Copy)]
pub struct ExportedFile<'a> {
    /// Its name, without a directory.
    pub name: &'a str,
    /// Its content.
    pub text: &'a str,
}

/// Which of the two exported files a refusal is about.
#[derive(Debug, Clone, Copy, PartialEq, Eq)]
pub enum ExportedKind {
    /// The `ChaosResult`.
    ChaosResult,
    /// The `ChaosEngine`.
    ChaosEngine,
}

impl std::fmt::Display for ExportedKind {
    fn fmt(&self, f: &mut std::fmt::Formatter<'_>) -> std::fmt::Result {
        f.write_str(match self {
            Self::ChaosResult => "ChaosResult",
            Self::ChaosEngine => "ChaosEngine",
        })
    }
}

/// Why a run gives no result.
#[derive(Debug, Clone, PartialEq, Eq, thiserror::Error)]
pub enum RunRefusal {
    /// The file is too large or is not one YAML or JSON document.
    #[error("the {file} file: {error}")]
    Unreadable {
        /// The file.
        file: ExportedKind,
        /// Why not.
        error: ReadError,
    },
    /// The file is another document.
    #[error("the file is not a {expected} of `litmuschaos.io/v1alpha1`: {found}")]
    AnotherKind {
        /// What it should be.
        expected: ExportedKind,
        /// What it says it is.
        found: String,
    },
    /// A field that every such file has is not there, or holds something else.
    #[error("the {file} file has no {what} at `{field}`")]
    NoValue {
        /// The file.
        file: ExportedKind,
        /// What the field should hold.
        what: &'static str,
        /// Its path.
        field: String,
    },
    /// The run was of another version of this proposal.
    #[error(
        "the result belongs to another version of this proposal: it names the engine `{found}`, \
         and this file gives `{expected}`"
    )]
    AnotherVersion {
        /// The engine the file names.
        found: String,
        /// The engine of the proposal.
        expected: String,
    },
    /// The run was of something else.
    #[error(
        "the result belongs to another proposal: it names the engine `{found}` and the experiment \
         `{experiment}`, and this file gives `{expected}` and `pod-delete`"
    )]
    AnotherProposal {
        /// The engine the file names.
        found: String,
        /// The experiment the file names.
        experiment: String,
        /// The engine of the proposal.
        expected: String,
    },
    /// The run goes on.
    #[error("the run is not finished: its verdict is `Awaited`")]
    NotFinished,
    /// The engine is not the one of the run.
    #[error("the ChaosEngine file is of `{found}`, and the result names the engine `{expected}`")]
    AnotherEngine {
        /// The engine of the file.
        found: String,
        /// The engine of the run.
        expected: String,
    },
    /// An engine of the same name, created again since.
    #[error(
        "the ChaosEngine file is of an engine created again under the same name: its uid is not \
         the `chaosUID` of the result"
    )]
    EngineCreatedAgain,
    /// The proposal has no digest.
    #[error("the proposal has no digest: {0}")]
    Digest(#[from] CanonicalJsonError),
}

/// The result of the run `chaos_result` was exported from, for a valid proposal. The time of the
/// run is the one `chaos_engine` gives, and is not known without it.
///
/// The same input always gives the same result: no clock is read.
///
/// # Errors
///
/// Fails when a file cannot be read, when the run is not one of this version of the proposal, and
/// when it is not finished.
pub fn result_of_run(
    proposal: &Proposal,
    chaos_result: ExportedFile<'_>,
    chaos_engine: Option<ExportedFile<'_>>,
) -> Result<ExperimentResult, RunRefusal> {
    let digest = proposal.digest()?;
    let engine = engine_name(&proposal.id, &digest);
    let run = ChaosResult::read(chaos_result)?;
    bind(&run, &proposal.id, &engine)?;
    if run.verdict == AWAITED {
        return Err(RunRefusal::NotFinished);
    }
    let time = match chaos_engine {
        None => RunTime::NotKnown {},
        Some(file) => time_of_run(&ChaosEngine::read(file, EXPERIMENT)?, &run, &engine)?,
    };
    let package = Package::of(proposal);
    let judged = reading::judge(&run, &package);
    Ok(ExperimentResult {
        api_version: ApiVersion::V1Alpha1,
        kind: ResultKind::ResilienceExperimentResult,
        proposal_id: proposal.id.clone(),
        proposal_digest: digest,
        reading: judged.reading,
        explanation: judged.explanation,
        verdict: without_urls(&run.verdict),
        phase: without_urls(&run.phase),
        time,
        workloads: (!run.workloads.is_empty()).then(|| {
            run.workloads
                .iter()
                .take(MAX_RUN_WORKLOADS)
                .cloned()
                .collect()
        }),
        probes: run
            .probes
            .iter()
            .map(|probe| ProbeOutcome {
                name: without_urls(&probe.name),
                role: package.role(&probe.name),
                verdict: without_urls(&probe.verdict),
                description: probe.description.as_deref().map(without_urls),
            })
            .collect(),
        error_output: run.error_output,
        counters: run.counters,
        chaos_result: run.identity,
        original: OriginalFile {
            file_name: chaos_result.name.to_owned(),
            sha256: sha256_hex(chaos_result.text.as_bytes()),
        },
    })
}

/// The engine name binds a run to one version of a proposal. Labels never do: a run stopped after
/// its start has lost them.
fn bind(run: &ChaosResult, id: &str, engine: &str) -> Result<(), RunRefusal> {
    if run.experiment == EXPERIMENT {
        if run.engine == engine {
            return Ok(());
        }
        let of_this_id = run
            .engine
            .strip_prefix(id)
            .and_then(|rest| rest.strip_prefix('-'));
        // Another id can start with this one: what follows is then no start of a digest.
        if of_this_id.is_some_and(|rest| {
            rest.len() == DIGEST_PREFIX
                && rest
                    .bytes()
                    .all(|byte| matches!(byte, b'0'..=b'9' | b'a'..=b'f'))
        }) {
            return Err(RunRefusal::AnotherVersion {
                found: quoted(&run.engine),
                expected: engine.to_owned(),
            });
        }
    }
    Err(RunRefusal::AnotherProposal {
        found: quoted(&run.engine),
        experiment: quoted(&run.experiment),
        expected: engine.to_owned(),
    })
}

fn time_of_run(file: &ChaosEngine, run: &ChaosResult, engine: &str) -> Result<RunTime, RunRefusal> {
    if file.name != engine {
        return Err(RunRefusal::AnotherEngine {
            found: quoted(&file.name),
            expected: engine.to_owned(),
        });
    }
    // Both are there in every export. When one is not, the name is all there is.
    if let (Some(engine_uid), Some(uid)) = (&file.uid, &run.identity.chaos_uid)
        && engine_uid != uid
    {
        return Err(RunRefusal::EngineCreatedAgain);
    }
    file.last_update_time
        .as_deref()
        .and_then(RunTime::from_engine)
        .ok_or_else(|| RunRefusal::NoValue {
            file: ExportedKind::ChaosEngine,
            what: "time in UTC for `pod-delete`",
            field: "status.experiments[].lastUpdateTime".to_owned(),
        })
}

/// A name of a file as a refusal shows it.
fn quoted(text: &str) -> String {
    shown(&without_urls(text))
}

/// What stands for a URL in a text of Litmus.
const REMOVED: &str = "[URL removed]";

/// A text without its URLs. Litmus writes the address of a probe in what it says of it, and a URL
/// is where a credential would be. One ends at a space or a double quote: Go writes both escaped.
fn without_urls(text: &str) -> String {
    let mut kept = String::with_capacity(text.len());
    let mut rest = text;
    while let Some((before, after)) = rest.split_once("://") {
        let scheme = before
            .trim_end_matches(|c: char| c.is_ascii_alphanumeric() || matches!(c, '+' | '-' | '.'));
        kept.push_str(scheme);
        kept.push_str(REMOVED);
        let end = after
            .find(|c: char| c.is_whitespace() || c == '"')
            .unwrap_or(after.len());
        rest = after.get(end..).unwrap_or_default();
    }
    kept.push_str(rest);
    kept
}

fn document(file: ExportedFile<'_>, kind: ExportedKind) -> Result<serde_json::Value, RunRefusal> {
    let is_json = file
        .name
        .rsplit_once('.')
        .is_some_and(|(_, extension)| extension.eq_ignore_ascii_case("json"));
    let read = if is_json {
        untrusted_json(file.text)
    } else {
        untrusted_yaml(file.text)
    };
    read.map_err(|error| RunRefusal::Unreadable { file: kind, error })
}

#[cfg(test)]
mod tests {
    use super::without_urls;

    #[test]
    fn no_url_is_left_in_a_text() {
        for (text, expected) in [
            ("", ""),
            ("no address: here", "no address: here"),
            (
                "The URL http://user:pa'ss@h.shop:8080/a?token=b did respond",
                "The URL [URL removed] did respond",
            ),
            (
                "Get \"https://h/a#b\": dial tcp 10.0.0.1:80: refused",
                "Get \"[URL removed]\": dial tcp 10.0.0.1:80: refused",
            ),
            ("http://a http://b", "[URL removed] [URL removed]"),
            ("http://ahttp://b", "[URL removed]"),
            ("é://x", "é[URL removed]"),
            ("://", "[URL removed]"),
        ] {
            assert_eq!(without_urls(text), expected, "{text}");
        }
    }
}

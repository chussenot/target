//! What is read of the two exported files, and nothing more. Their documents are open: the CRD of
//! a `ChaosResult` takes any content, so every field is asked for by its path.

use serde_json::Value;
use target_proposal::canonical_json::MAX_SAFE_INTEGER;
use target_proposal::{ChaosResultIdentity, Counters, ErrorOutput, RunWorkload};

use super::{ExportedFile, ExportedKind, RunRefusal, document, quoted, without_urls};

const API_VERSION: &str = "litmuschaos.io/v1alpha1";

/// What is read of a `ChaosResult`.
pub(super) struct ChaosResult {
    pub(super) identity: ChaosResultIdentity,
    pub(super) engine: String,
    pub(super) experiment: String,
    pub(super) phase: String,
    pub(super) verdict: String,
    /// That the experiment ended with an error, and its code when it has the form of one. Litmus
    /// puts what the cluster answered beside it: that text is left where it is.
    pub(super) error_output: Option<ErrorOutput>,
    pub(super) counters: Counters,
    /// The workloads Litmus wrote that it selected pods of to delete, those that are one. Without
    /// any, nothing was deleted.
    pub(super) workloads: Vec<RunWorkload>,
    pub(super) probes: Vec<Probe>,
}

pub(super) struct Probe {
    pub(super) name: String,
    pub(super) verdict: String,
    pub(super) description: Option<String>,
}

/// What is read of a `ChaosEngine`.
pub(super) struct ChaosEngine {
    pub(super) name: String,
    pub(super) uid: Option<String>,
    pub(super) last_update_time: Option<String>,
}

impl ChaosResult {
    pub(super) fn read(file: ExportedFile<'_>) -> Result<Self, RunRefusal> {
        let kind = ExportedKind::ChaosResult;
        let document = document(file, kind)?;
        let root = Field::root(&document, kind)?;
        let metadata = root.child("metadata");
        let labels = metadata.child("labels");
        let spec = root.child("spec");
        let status = root.child("status");
        let outcome = status.child("experimentStatus");
        let history = status.child("history");
        let error = outcome.child("errorOutput");
        Ok(Self {
            identity: ChaosResultIdentity {
                name: without_urls(&metadata.child("name").text()?),
                namespace: without_urls(&metadata.child("namespace").text()?),
                uid: without_urls(&metadata.child("uid").text()?),
                chaos_uid: labels.child("chaosUID").text_if_any()?.map(cleaned),
                job_name: labels.child("job-name").text_if_any()?.map(cleaned),
            },
            engine: spec.child("engine").text()?,
            experiment: spec.child("experiment").text()?,
            phase: outcome.child("phase").text()?,
            verdict: outcome.child("verdict").text()?,
            error_output: error.value.filter(|value| !is_empty(value)).map(|value| {
                let code = value.get("errorCode").and_then(Value::as_str);
                ErrorOutput {
                    error_code: code
                        .filter(|code| is_error_code(code))
                        .map(ToOwned::to_owned),
                    reason: None,
                }
            }),
            counters: Counters {
                passed_runs: history.child("passedRuns").count_if_any()?,
                failed_runs: history.child("failedRuns").count_if_any()?,
                stopped_runs: history.child("stoppedRuns").count_if_any()?,
            },
            workloads: history
                .child("targets")
                .items()?
                .iter()
                .filter_map(|target| {
                    let said = |key| target.value?.get(key)?.as_str();
                    RunWorkload::new(said("kind")?, said("name")?)
                })
                .collect(),
            probes: status
                .child("probeStatuses")
                .items()?
                .iter()
                .map(|probe| {
                    let status = probe.child("status");
                    Ok(Probe {
                        name: probe.child("name").text()?,
                        verdict: status.child("verdict").text()?,
                        description: status.child("description").text_if_any()?,
                    })
                })
                .collect::<Result<_, RunRefusal>>()?,
        })
    }
}

/// Whether a value says nothing: Litmus writes an error it does not have as nothing at all.
fn is_empty(value: &Value) -> bool {
    match value {
        Value::Null => true,
        Value::String(text) => text.is_empty(),
        Value::Array(items) => items.is_empty(),
        Value::Object(members) => members.values().all(is_empty),
        Value::Bool(_) | Value::Number(_) => false,
    }
}

/// The most characters of an error code.
const MAX_ERROR_CODE: usize = 64;

/// Whether a text has the form of the error codes of Litmus: `STATUS_CHECKS_ERROR`.
fn is_error_code(text: &str) -> bool {
    text.len() <= MAX_ERROR_CODE
        && text.starts_with(|first: char| first.is_ascii_uppercase())
        && text
            .bytes()
            .all(|byte| matches!(byte, b'A'..=b'Z' | b'0'..=b'9' | b'_'))
}

fn cleaned(text: String) -> String {
    without_urls(&text)
}

impl ChaosEngine {
    pub(super) fn read(file: ExportedFile<'_>, experiment: &str) -> Result<Self, RunRefusal> {
        let kind = ExportedKind::ChaosEngine;
        let document = document(file, kind)?;
        let root = Field::root(&document, kind)?;
        let metadata = root.child("metadata");
        let mut last_update_time = None;
        for run in root.child("status").child("experiments").items()? {
            if run.child("name").text()? == experiment {
                last_update_time = run.child("lastUpdateTime").text_if_any()?;
                break;
            }
        }
        Ok(Self {
            name: metadata.child("name").text()?,
            uid: metadata.child("uid").text_if_any()?,
            last_update_time,
        })
    }
}

/// A place of a document, whether something is there or not. A `null` is nothing.
struct Field<'a> {
    value: Option<&'a Value>,
    path: String,
    file: ExportedKind,
}

impl<'a> Field<'a> {
    /// The document, when it says it is a resource of this kind.
    fn root(document: &'a Value, file: ExportedKind) -> Result<Self, RunRefusal> {
        let said = |key| document.get(key).and_then(Value::as_str);
        let expected = file.to_string();
        if said("kind") == Some(expected.as_str()) && said("apiVersion") == Some(API_VERSION) {
            return Ok(Self {
                value: Some(document),
                path: String::new(),
                file,
            });
        }
        let name =
            |key| said(key).map_or("nothing".to_owned(), |text| format!("`{}`", quoted(text)));
        Err(RunRefusal::AnotherKind {
            expected: file,
            found: format!(
                "its `kind` is {}, its `apiVersion` {}",
                name("kind"),
                name("apiVersion")
            ),
        })
    }

    /// The member of a mapping. Something else than a mapping has none.
    fn child(&self, key: &str) -> Self {
        Self {
            value: self
                .value
                .and_then(|value| value.get(key))
                .filter(|value| !value.is_null()),
            path: if self.path.is_empty() {
                key.to_owned()
            } else {
                format!("{}.{key}", self.path)
            },
            file: self.file,
        }
    }

    fn no(&self, what: &'static str) -> RunRefusal {
        RunRefusal::NoValue {
            file: self.file,
            what,
            field: self.path.clone(),
        }
    }

    fn text(&self) -> Result<String, RunRefusal> {
        self.text_if_any()?.ok_or_else(|| self.no("text"))
    }

    fn text_if_any(&self) -> Result<Option<String>, RunRefusal> {
        self.value
            .map(|value| {
                let text = value.as_str().ok_or_else(|| self.no("text"))?;
                Ok(text.to_owned())
            })
            .transpose()
    }

    fn count_if_any(&self) -> Result<Option<u64>, RunRefusal> {
        self.value
            .map(|value| {
                value
                    .as_u64()
                    .filter(|count| *count <= MAX_SAFE_INTEGER)
                    .ok_or_else(|| self.no("count"))
            })
            .transpose()
    }

    /// The items of a list, none when it is absent.
    fn items(&self) -> Result<Vec<Self>, RunRefusal> {
        let Some(value) = self.value else {
            return Ok(Vec::new());
        };
        let items = value.as_array().ok_or_else(|| self.no("list"))?;
        Ok(items
            .iter()
            .enumerate()
            .map(|(index, item)| Self {
                value: Some(item),
                path: format!("{}[{index}]", self.path),
                file: self.file,
            })
            .collect())
    }
}

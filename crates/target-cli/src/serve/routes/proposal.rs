//! `GET /api/v1/proposal` (spec `http-api`, "Draft endpoint", "Refusal answered with 200 and a
//! typed body" and "Proposal as YAML over HTTP"; spec `proposal-generation`): the draft of an
//! experiment proposal for one target, or the refusal, as `target proposal draft` gives it.
//!
//! | Parameter | Value |
//! |---|---|
//! | `ref` | the entity ref of a Component, an API or a Resource |
//! | `edge` | the id of a dependency edge, `source class target`: always refused, with the reason |
//! | `label` | optional: the label the draft is for |
//! | `format` | `json` (default) or `yaml` |
//! | `snapshot` | optional: the snapshot to answer from |
//!
//! One of `ref` and `edge`, never both. A refusal is an answer: `200`, and JSON whatever the
//! format asked. With `format=yaml` the body of a draft is the proposal alone, the bytes the
//! command prints, and the snapshot id travels in `X-Target-Snapshot`; the proposal holds it
//! too, in `origin.snapshotId`.
//!
//! The draft is made from the whole dossier: no parameter bounds its lists. Nothing is stored.

use axum::response::Response;

use target_core::dto::Envelope;
use target_core::dto::proposal::DraftAnswer;
use target_core::dto::targets::LabelId;
use target_core::proposal::{self, DecisionError};
use utoipa::{IntoParams, ToSchema};

use super::{Routes, dossier};
use crate::serve::extract::{Params, Pinned, echo};
use crate::serve::openapi::{Invalid, Missing, Refused, SnapshotParam};
use crate::serve::problem::{Problem, ProblemKind};
use crate::serve::respond;

/// The name of the parameter that names a target.
pub const REF_PARAM: &str = dossier::REF_PARAM;
/// The name of the parameter that names a dependency edge.
pub const EDGE_PARAM: &str = "edge";
/// The name of the parameter that chooses the label.
pub const LABEL_PARAM: &str = "label";
/// The name of the parameter that chooses the form of a proposal.
pub const FORMAT_PARAM: &str = dossier::FORMAT_PARAM;

/// The route of a proposal.
pub fn routes() -> Routes {
    Routes::new().get("/proposal", read)
}

/// The form of a proposal.
#[derive(Debug, Clone, Copy, PartialEq, Eq, ToSchema)]
#[schema(rename_all = "lowercase")]
pub enum Format {
    /// The JSON document, in the envelope of its snapshot.
    Json,
    /// The proposal alone, as YAML.
    Yaml,
}

/// The parameters of a proposal.
#[derive(Debug, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct ProposalParams {
    /// The entity ref of the target the draft is for: a Component, an API or a Resource of
    /// the dependency projection. Give `ref` or `edge`, and not both.
    #[param(rename = "ref", example = "component:default/orders")]
    pub entity_ref: Option<String>,
    /// The id of a declared dependency edge, `source class target` as every response writes
    /// it. No draft is given for an edge: the answer is a refusal that says why. Give `ref`
    /// or `edge`, and not both.
    pub edge: Option<String>,
    /// The label the draft is for. Without the parameter: the first the target carries of
    /// `potential-spof`, `fan-in-hub` and `transit-point`; `shared-api` for an API.
    #[param(inline)]
    pub label: Option<LabelId>,
    /// The form of a draft: the JSON document, or the proposal alone as YAML. A refusal is
    /// JSON in both. Without the parameter: `json`.
    #[param(inline)]
    pub format: Option<Format>,
}

fn format_of(params: &Params) -> Result<Format, Problem> {
    match params.one(FORMAT_PARAM)? {
        None | Some("json") => Ok(Format::Json),
        Some("yaml") => Ok(Format::Yaml),
        Some(_) => Err(Problem::invalid_parameter(FORMAT_PARAM, "`json` or `yaml`")),
    }
}

fn label_of(params: &Params) -> Result<Option<LabelId>, Problem> {
    params
        .one(LABEL_PARAM)?
        .map(|label| {
            LabelId::parse(label).ok_or_else(|| {
                let known: Vec<&str> = LabelId::ALL.iter().map(|label| label.id()).collect();
                Problem::invalid_parameter(
                    LABEL_PARAM,
                    &format!("not a label; one of: {}", known.join(", ")),
                )
            })
        })
        .transpose()
}

/// The one ref or edge id a draft is asked for. An edge id holds spaces and a ref none: what is
/// not of the form its parameter names is not in the snapshot.
fn asked_of(params: &Params) -> Result<String, Problem> {
    let (name, asked) = match (params.one(REF_PARAM)?, params.one(EDGE_PARAM)?) {
        (Some(entity_ref), None) => (REF_PARAM, entity_ref),
        (None, Some(edge)) => (EDGE_PARAM, edge),
        _ => {
            return Err(Problem::new(ProblemKind::InvalidParameter)
                .with_detail(format!("give one of `{REF_PARAM}` and `{EDGE_PARAM}`")));
        }
    };
    if asked.trim().is_empty() {
        return Err(Problem::invalid_parameter(name, "an empty value"));
    }
    match (name == EDGE_PARAM, proposal::is_edge_id(asked)) {
        (true, false) => Err(no_such_edge(asked)),
        (false, true) => Err(Problem::new(ProblemKind::NotFound).with_detail(format!(
            "`{}` is not an entity of the snapshot",
            echo(asked)
        ))),
        _ => Ok(asked.to_owned()),
    }
}

fn no_such_edge(id: &str) -> Problem {
    Problem::new(ProblemKind::NotFound).with_detail(format!(
        "`{}` is not a declared edge of the snapshot",
        echo(id)
    ))
}

/// Why no answer was made, in the words of the service: what the client sent is repeated
/// bounded and escaped.
fn refused(error: &DecisionError) -> Problem {
    match error {
        DecisionError::Dossier(error) => dossier::refused(error),
        DecisionError::EdgeNotFound(id) => no_such_edge(id),
        DecisionError::EdgeOutsideProjection { id, reason } => Problem::invalid_parameter(
            EDGE_PARAM,
            &format!(
                "the edge `{}` is not in the dependency projection: {reason}",
                echo(id)
            ),
        ),
        // Nothing the client asked: the configuration of the service, or its analysis.
        DecisionError::Origin(_) | DecisionError::Proposal(_) => failed(error),
    }
}

fn failed(error: &dyn std::fmt::Display) -> Problem {
    tracing::error!(reason = %error, "a draft could not be made");
    ProblemKind::Internal.into()
}

/// The draft of an experiment proposal for one target.
///
/// A draft is a proposal a person completes: the question the label asks, the workload and
/// the probe as far as the catalog declares them, and where each of these facts comes from.
/// It is incomplete by design, it is stored nowhere, and TARGET runs no experiment. Every
/// blast radius it repeats is an upper bound over declared dependencies.
///
/// `data.outcome` is `draft` or `refusal`. A refusal is an answer and not an error: most
/// labels, and every dependency edge, give one, with a stable reason. The document
/// `target proposal draft --format json` prints. With `format=yaml` the body of a draft is
/// the proposal alone, the bytes the command prints, and the snapshot id travels in
/// `X-Target-Snapshot`; it is also the `origin.snapshotId` of the proposal. A refusal stays
/// JSON.
#[utoipa::path(
    get,
    path = "/api/v1/proposal",
    operation_id = "getProposal",
    tag = "proposals",
    params(ProposalParams, SnapshotParam),
    responses(
        (
            status = 200,
            description = "The draft or the refusal: JSON by default, in the envelope of its snapshot. With `format=yaml` a draft is the text of a YAML document of the schema `Proposal`, and a refusal is JSON.",
            content(
                (Envelope<DraftAnswer> = "application/json"),
                (String = "application/yaml")
            ),
            headers(
                ("X-Target-Snapshot" = String, description = "The id of the snapshot the draft was made from. Present with a YAML body, which has no envelope to carry it.")
            )
        ),
        Invalid,
        Missing,
        Refused
    )
)]
pub(crate) async fn read(pinned: Pinned, params: Params) -> Result<Response, Problem> {
    let format = format_of(&params)?;
    let label = label_of(&params)?;
    let asked = asked_of(&params)?;
    respond::off_the_executor(move || {
        let report = proposal::report(&pinned.snapshot, &pinned.analysis, &asked, label)
            .map_err(|error| refused(&error))?;
        match (format, &report.data) {
            (Format::Yaml, DraftAnswer::Draft(draft)) => {
                let yaml = draft.proposal.to_yaml().map_err(|error| failed(&error))?;
                Ok(respond::yaml(&pinned, yaml))
            }
            _ => Ok(respond::json(&pinned, &pinned.stamped(report))),
        }
    })
    .await?
}

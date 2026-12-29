//! `GET /api/v1/whatif` (spec `http-api`, "What-if request limits"; spec `graph-analytics`,
//! "What-if removal"): what removing nodes and dependency edges changes, the document
//! `target whatif --format json` prints. A `GET`: nothing is removed anywhere, the snapshot
//! is what it was.
//!
//! | Parameter | Value |
//! |---|---|
//! | `remove` | repeatable: the entity ref of a node to remove |
//! | `removeEdge` | repeatable: the id of a dependency edge to remove, `source class target` as every response writes it |
//! | `recomputeBetweenness` | `true` or `false` (default): whether betweenness is recomputed on the reduced graph |
//! | `snapshot` | optional: the snapshot to answer from |
//!
//! At least one removal and at most 50, `remove` and `removeEdge` together. A removal the
//! snapshot does not hold is a `404`; one outside the dependency projection is a `400` that
//! says why.
//!
//! A what-if analyses the reduced graph: it is the one endpoint that computes. It runs on a
//! thread that serves no request, and at most `Limits::whatif_concurrency` of them run at
//! once: one more is answered `503` with `Retry-After`, never queued. A computation keeps
//! its place until it ends, even when its request was given up.

use axum::extract::State;
use axum::response::Response;

use target_core::whatif::{self, MAX_REMOVALS, WhatIfError, WhatIfRequest};

use super::Routes;
use crate::serve::extract::{Params, Pinned, echo};
use crate::serve::openapi::{Invalid, Missing, Refused, SnapshotParam};
use crate::serve::problem::{Problem, ProblemKind};
use crate::serve::respond;
use crate::serve::state::AppState;
use target_core::dto::Envelope;
use target_core::dto::whatif::WhatIf;
use utoipa::IntoParams;

/// The name of the parameter that names a node to remove.
pub const REMOVE_PARAM: &str = "remove";
/// The name of the parameter that names a dependency edge to remove.
pub const REMOVE_EDGE_PARAM: &str = "removeEdge";
/// The name of the parameter that asks for the betweenness of the reduced graph.
pub const RECOMPUTE_PARAM: &str = "recomputeBetweenness";

/// The parameters of a what-if.
#[derive(Debug, IntoParams)]
#[into_params(parameter_in = Query, rename_all = "camelCase")]
pub struct WhatIfParams {
    /// The entity ref of a node to remove: a Component, an API or a Resource of the
    /// dependency projection. Repeatable. At least one removal and at most 50, `remove` and
    /// `removeEdge` together.
    #[param(max_items = 50)]
    pub remove: Option<Vec<String>>,
    /// The id of a declared dependency edge to remove, `source class target` as every
    /// response writes it. Repeatable. At least one removal and at most 50, `remove` and
    /// `removeEdge` together.
    #[param(max_items = 50)]
    pub remove_edge: Option<Vec<String>>,
    /// Whether betweenness is computed again on the reduced graph.
    #[param(default = false)]
    pub recompute_betweenness: Option<bool>,
}

/// The route of the what-if.
pub fn routes() -> Routes {
    Routes::new().get("/whatif", compute)
}

fn owned(values: Vec<&str>) -> Vec<String> {
    values.into_iter().map(str::to_owned).collect()
}

/// The removal the parameters ask.
fn request_of(params: &Params) -> Result<WhatIfRequest, Problem> {
    let remove = params.all(REMOVE_PARAM);
    let remove_edges = params.all(REMOVE_EDGE_PARAM);
    let given = remove.len() + remove_edges.len();
    if given == 0 {
        return Err(Problem::invalid_parameter(
            REMOVE_PARAM,
            "at least one `remove` or `removeEdge` is required",
        ));
    }
    if given > MAX_REMOVALS {
        return Err(Problem::invalid_parameter(
            REMOVE_PARAM,
            &format!(
                "{given} removals were asked and at most {MAX_REMOVALS} are accepted, `remove` \
                 and `removeEdge` together"
            ),
        ));
    }
    for (name, values) in [(REMOVE_PARAM, &remove), (REMOVE_EDGE_PARAM, &remove_edges)] {
        if values.iter().any(|value| value.trim().is_empty()) {
            return Err(Problem::invalid_parameter(name, "an empty value"));
        }
    }
    let recompute_betweenness = match params.one(RECOMPUTE_PARAM)? {
        None | Some("false") => false,
        Some("true") => true,
        Some(_) => {
            return Err(Problem::invalid_parameter(
                RECOMPUTE_PARAM,
                "`true` or `false`",
            ));
        }
    };
    Ok(WhatIfRequest {
        remove: owned(remove),
        remove_edges: owned(remove_edges),
        recompute_betweenness,
    })
}

/// Why a what-if was refused, in the words of the service: what the client sent is repeated
/// bounded and escaped.
fn refused(error: &WhatIfError) -> Problem {
    match error {
        WhatIfError::TooMany { given, max } => Problem::invalid_parameter(
            REMOVE_PARAM,
            &format!("{given} removals were asked and at most {max} are accepted"),
        ),
        WhatIfError::NodeNotFound(id) => Problem::new(ProblemKind::NotFound)
            .with_detail(format!("`{}` is not an entity of the snapshot", echo(id))),
        WhatIfError::NodeOutsideProjection { id, kind } => Problem::invalid_parameter(
            REMOVE_PARAM,
            &format!(
                "`{}` is a {kind}: the entity is not in the dependency projection; only a \
                 Component, an API or a Resource can be removed",
                echo(id),
                kind = echo(kind)
            ),
        ),
        WhatIfError::EdgeNotFound(id) => Problem::new(ProblemKind::NotFound).with_detail(format!(
            "`{}` is not a declared edge of the snapshot",
            echo(id)
        )),
        WhatIfError::EdgeOutsideProjection { id, reason } => Problem::invalid_parameter(
            REMOVE_EDGE_PARAM,
            &format!(
                "the edge `{}` is not in the dependency projection: {reason}",
                echo(id)
            ),
        ),
        WhatIfError::NamedTwice(id) => Problem::invalid_parameter(
            // An edge id holds two spaces; a ref holds none.
            if id.contains(' ') {
                REMOVE_EDGE_PARAM
            } else {
                REMOVE_PARAM
            },
            &format!("`{}` is named more than once", echo(id)),
        ),
        WhatIfError::EdgeOfRemovedNode { edge, node } => Problem::invalid_parameter(
            REMOVE_EDGE_PARAM,
            &format!(
                "the edge `{}` is already removed with its end `{}`",
                echo(edge),
                echo(node)
            ),
        ),
    }
}

/// What removing nodes and declared dependency edges changes.
///
/// Computed on the dependency projection without what is removed: the nodes that no longer
/// reach what they required, the groups that come apart, and the labels and counts that
/// change. An upper bound over declared dependencies, not a prediction. The document
/// `target whatif --format json` prints. Nothing is removed anywhere: the snapshot is what
/// it was. At most a configured number of computations run at once; one more is answered
/// `503` with `Retry-After`.
#[utoipa::path(
    get,
    path = "/api/v1/whatif",
    operation_id = "getWhatIf",
    tag = "analysis",
    params(WhatIfParams, SnapshotParam),
    responses(
        (status = 200, description = "The what-if document, in the envelope of its snapshot.", body = Envelope<WhatIf>),
        Invalid,
        Missing,
        Refused
    )
)]
pub(crate) async fn compute(
    pinned: Pinned,
    State(state): State<AppState>,
    params: Params,
) -> Result<Response, Problem> {
    // Everything that can be refused without computing is refused before a place is taken.
    let request = request_of(&params)?;
    let place = state
        .whatif_place()
        .ok_or_else(|| Problem::busy(state.limits().retry_after_seconds))?;
    let gate = state.whatif_gate();
    respond::off_the_executor(move || {
        // Held until the computation ends, whatever becomes of the request.
        let _place = place;
        if let Some(gate) = gate {
            gate.pass();
        }
        // On this thread: the worker threads of the analysis belong to the refresh.
        let report = whatif::report(&pinned.snapshot, &pinned.analysis, &request, None)
            .map_err(|error| refused(&error))?;
        Ok(respond::json(&pinned, &pinned.stamped(report)))
    })
    .await?
}

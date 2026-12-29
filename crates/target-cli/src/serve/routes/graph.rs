//! `GET /api/v1/graph/neighborhood`, `/graph/path` and `/graph/overview` (spec `http-api`,
//! "Neighborhood cap and truncation marker", "Dependency path endpoint" and "Overview
//! aggregated by system and domain"): what the Topology Explorer draws, read from the
//! dependency projection of the snapshot.
//!
//! `graph/neighborhood`
//!
//! | Parameter | Value |
//! |---|---|
//! | `ref` | required: the entity ref of the centre, a Component, an API or a Resource |
//! | `depth` | 1 to 3, default 1: how many edges away from the centre |
//! | `direction` | `dependents`, `dependencies` or `both` (default) |
//! | `classes` | the dependency classes followed and returned, separated by commas or repeated: `technical`, `infrastructure`, `api-consumption`, `api-provision`. Default: all four |
//! | `snapshot` | optional: the snapshot to answer from |
//!
//! At most 500 elements, nodes plus edges. `data.truncated` says whether anything was left
//! out, `data.truncatedBy` why, each node how many of its neighbours are not returned
//! (`hiddenNeighbors`), and `data.hiddenEdges` how many edges between returned nodes are
//! not.
//!
//! `graph/path`
//!
//! | Parameter | Value |
//! |---|---|
//! | `from` | required: the entity ref of the node that requires |
//! | `to` | required: the entity ref of the node required |
//! | `snapshot` | optional: the snapshot to answer from |
//!
//! `200` with `found: false` and the statement "no declared dependency path" when `from`
//! does not require `to`: never `404`, and never the other direction.
//!
//! `graph/overview`
//!
//! | Parameter | Value |
//! |---|---|
//! | `snapshot` | optional: the snapshot to answer from |

use std::collections::BTreeSet;

use axum::Router;
use axum::response::Response;
use axum::routing::get;

use target_core::dto::graph::Direction;
use target_core::graph::{self, GraphError, MAX_DEPTH, MAX_ELEMENTS, NeighborhoodRequest};
use target_core::model::EdgeClass;
use target_core::projection::DEPENDENCY_CLASSES;

use super::dossier::REF_PARAM;
use crate::serve::extract::{Params, Pinned, echo};
use crate::serve::problem::{Problem, ProblemKind};
use crate::serve::respond;
use crate::serve::state::AppState;

/// The name of the parameter that bounds a neighbourhood in edges.
pub const DEPTH_PARAM: &str = "depth";
/// The name of the parameter that chooses the way a neighbourhood is expanded.
pub const DIRECTION_PARAM: &str = "direction";
/// The name of the parameter that chooses the dependency classes of a neighbourhood.
pub const CLASSES_PARAM: &str = "classes";
/// The name of the parameter that names the node a path starts from.
pub const FROM_PARAM: &str = "from";
/// The name of the parameter that names the node a path ends at.
pub const TO_PARAM: &str = "to";

/// The depth of a neighbourhood when none is asked.
pub const DEFAULT_DEPTH: u32 = 1;

/// The routes of the graph queries.
pub fn router() -> Router<AppState> {
    Router::new()
        .route("/graph/neighborhood", get(neighborhood))
        .route("/graph/path", get(path))
        .route("/graph/overview", get(overview))
}

/// Why a graph query was refused, in the words of the service, naming `parameter` when the
/// request is invalid: what the client sent is repeated bounded and escaped.
fn refused(error: &GraphError, parameter: &str) -> Problem {
    match error {
        GraphError::NotFound(id) => Problem::new(ProblemKind::NotFound)
            .with_detail(format!("`{}` is not an entity of the snapshot", echo(id))),
        GraphError::OutsideProjection { id, kind } => Problem::invalid_parameter(
            parameter,
            &format!(
                "`{}` is a {kind}: it is not in the dependency projection, which holds \
                 Components, APIs and Resources",
                echo(id),
                kind = echo(kind)
            ),
        ),
        GraphError::ExcludedType(id) => Problem::invalid_parameter(
            parameter,
            &format!(
                "`{}` has an excluded type: a dependency path can cross it, not start or end \
                 at it",
                echo(id)
            ),
        ),
        GraphError::Depth(_) => depth_refused(),
        GraphError::Class(_) => classes_refused(),
    }
}

fn depth_refused() -> Problem {
    Problem::invalid_parameter(DEPTH_PARAM, &format!("a number from 1 to {MAX_DEPTH}"))
}

fn classes_refused() -> Problem {
    let known: Vec<&str> = DEPENDENCY_CLASSES
        .iter()
        .map(|class| class.as_str())
        .collect();
    Problem::invalid_parameter(
        CLASSES_PARAM,
        &format!("one or more of: {}, separated by commas", known.join(", ")),
    )
}

/// The neighbourhood the parameters ask.
fn request_of(params: &Params) -> Result<NeighborhoodRequest, Problem> {
    let depth = match params.one(DEPTH_PARAM)? {
        None => DEFAULT_DEPTH,
        Some(asked) => match asked.parse::<u32>() {
            Ok(depth) if (1..=MAX_DEPTH).contains(&depth) => depth,
            _ => return Err(depth_refused()),
        },
    };
    let direction = match params.one(DIRECTION_PARAM)? {
        None => Direction::Both,
        Some(asked) => Direction::parse(asked).ok_or_else(|| {
            Problem::invalid_parameter(DIRECTION_PARAM, "`dependents`, `dependencies` or `both`")
        })?,
    };
    let given = params.all(CLASSES_PARAM);
    let mut classes: BTreeSet<EdgeClass> = BTreeSet::new();
    for name in given.iter().flat_map(|value| value.split(',')) {
        let class = DEPENDENCY_CLASSES
            .into_iter()
            .find(|class| class.as_str() == name.trim())
            .ok_or_else(classes_refused)?;
        classes.insert(class);
    }
    // Given and empty is not "every class": it asks for none, and none draws nothing.
    if !given.is_empty() && classes.is_empty() {
        return Err(classes_refused());
    }
    Ok(NeighborhoodRequest {
        center: params.required(REF_PARAM)?.to_owned(),
        depth,
        direction,
        classes,
        limit: MAX_ELEMENTS,
    })
}

async fn neighborhood(pinned: Pinned, params: Params) -> Result<Response, Problem> {
    let request = request_of(&params)?;
    respond::off_the_executor(move || {
        let (found, _work) = graph::neighborhood(&pinned.snapshot, &pinned.analysis, &request)
            .map_err(|error| refused(&error, REF_PARAM))?;
        Ok(respond::json(&pinned, &pinned.envelope(found)))
    })
    .await?
}

async fn path(pinned: Pinned, params: Params) -> Result<Response, Problem> {
    let from = params.required(FROM_PARAM)?.to_owned();
    let to = params.required(TO_PARAM)?.to_owned();
    respond::off_the_executor(move || {
        // Which of the two a refusal is about: `from` is read first.
        let asked_from = graph::node_id(&from);
        let at_fault = |error: &GraphError| match error {
            GraphError::OutsideProjection { id, .. } | GraphError::ExcludedType(id)
                if *id != asked_from =>
            {
                TO_PARAM
            }
            _ => FROM_PARAM,
        };
        let found = graph::path(&pinned.snapshot, &pinned.analysis, &from, &to)
            .map_err(|error| refused(&error, at_fault(&error)))?;
        Ok(respond::json(&pinned, &pinned.envelope(found)))
    })
    .await?
}

async fn overview(pinned: Pinned) -> Result<Response, Problem> {
    respond::off_the_executor(move || {
        let overview = graph::overview(&pinned.analysis);
        respond::json(&pinned, &pinned.envelope(overview))
    })
    .await
}

//! `GET /api/v1/targets` (spec `http-api`, "Target sorting with deterministic ties",
//! "Target facet filters" and "Cursor pagination bound to a snapshot"; spec
//! `graph-analytics`, "Target ranking and sorting"): the targets document of the snapshot,
//! the one `target targets --format json` prints, one page of its rows at a time.
//!
//! | Parameter | Value |
//! |---|---|
//! | `sort` | a dimension, the smallest value first; with a leading `-`, the greatest first. Default `-blast-radius`. Ties are in the order of the entity refs, whatever the direction |
//! | `kind` | repeatable: keep the targets of one of these kinds (`component`, `api`, `resource`) |
//! | `system` | repeatable: keep the targets that declare one of these systems, as full entity refs |
//! | `domain` | repeatable: keep the targets whose system declares one of these domains |
//! | `owner` | repeatable: keep the targets that declare one of these owners |
//! | `label` | repeatable: keep the targets, and the dependency edges, that carry one of these labels, by identifier |
//! | `q` | keep the targets whose name or title holds this text, whatever the case; at most 128 characters |
//! | `limit` | the most rows of the page: 1 to 500, default 50 |
//! | `cursor` | the `nextCursor` of the page before |
//! | `snapshot` | optional: the snapshot to answer from |
//!
//! The values of one filter are alternatives; the filters combine conjunctively. A filter
//! selects rows and changes no value. A value that matches nothing gives an empty list.
//!
//! `data.targets` is the page; `data.matched` counts the rows of every page together, and
//! `data.nextCursor` is present when more rows follow. A page repeats nothing that grows
//! with the snapshot (spec `http-api`, "Targets page and facets"): it has no `edges`, the
//! labels of a dependency edge being in the dossier of either end, and `data.groups` holds
//! only the cycles and islands the labels of its rows name, each with a sample of its
//! members. `data.facets` gives the values of the five facet filters with the number of
//! targets of the whole snapshot that have each: the analysis computes them once, and no
//! filter changes them. Everything else is the document of the command.
//!
//! A cursor names its snapshot: a request that follows one is answered from that snapshot,
//! whatever was refreshed since, and `410` once the service no longer holds it.

use axum::extract::State;
use axum::response::Response;

use target_core::dto::targets::{Dimension, LabelId, PlatformFilter, TargetsQuery};
use target_core::targets;

use super::Routes;
use crate::serve::cursor::{Cursor, list_digest};
use crate::serve::extract::{
    CURSOR_PARAM, PageParams, Params, Pinned, Ready, SNAPSHOT_PARAM, pinned_of,
};
use crate::serve::openapi::{CursorGone, Invalid, Missing, Refused, SnapshotParam};
use crate::serve::problem::{Problem, ProblemKind};
use crate::serve::respond;
use crate::serve::state::AppState;
use target_core::dto::Envelope;
use target_core::dto::targets::TargetsPage;
use utoipa::openapi::RefOr;
use utoipa::openapi::schema::{ObjectBuilder, Schema, Type};
use utoipa::{IntoParams, PartialSchema, ToSchema};

/// The name of the parameter that orders the targets.
pub const SORT_PARAM: &str = "sort";
/// The name of the parameter that searches the names and titles.
pub const Q_PARAM: &str = "q";
/// The most characters of `q`.
pub const MAX_Q_CHARS: usize = 128;

/// The parameters of the targets.
#[derive(Debug, IntoParams)]
#[into_params(parameter_in = Query)]
pub struct TargetsParams {
    /// The order of the rows: a dimension, the smallest value first; with a leading `-`,
    /// the greatest first. Rows with equal values are in the order of their entity refs,
    /// whatever the direction.
    #[param(inline)]
    pub sort: Option<Sort>,
    /// Keep the targets of one of these kinds: `component`, `api` or `resource`.
    /// Repeatable; a kind that matches nothing gives an empty list.
    pub kind: Option<Vec<String>>,
    /// Keep the targets that declare one of these systems, as full entity refs. Repeatable.
    pub system: Option<Vec<String>>,
    /// Keep the targets whose system declares one of these domains, as full entity refs.
    /// Repeatable.
    pub domain: Option<Vec<String>>,
    /// Keep the targets that declare one of these owners, as full entity refs. Repeatable.
    pub owner: Option<Vec<String>>,
    /// Keep the targets, and the dependency edges, that carry one of these labels.
    /// Repeatable.
    #[param(inline)]
    pub label: Option<Vec<LabelId>>,
    /// Keep the targets whose name or title holds this text, whatever the case.
    #[param(max_length = 128)]
    pub q: Option<String>,
    /// The most rows of the page.
    #[param(default = 50, minimum = 1, maximum = 500)]
    pub limit: Option<u32>,
    /// The `data.nextCursor` of the page before. Opaque, and bound to its snapshot and to
    /// the order and filters it was issued for: send it with the same `sort` and filters.
    pub cursor: Option<String>,
}

/// A value of `sort`, for the OpenAPI document: every dimension, in both directions.
#[derive(Debug)]
pub struct Sort;

impl PartialSchema for Sort {
    fn schema() -> RefOr<Schema> {
        let values: Vec<String> = Dimension::ALL
            .iter()
            .flat_map(|dimension| [dimension.id().to_owned(), format!("-{}", dimension.id())])
            .collect();
        ObjectBuilder::new()
            .schema_type(Type::String)
            .enum_values(Some(values))
            .default(Some(format!("-{}", Dimension::BlastRadius.id()).into()))
            .into()
    }
}

impl ToSchema for Sort {}

/// The route of the targets.
pub fn routes() -> Routes {
    Routes::new().get("/targets", list)
}

fn owned(values: Vec<&str>) -> Vec<String> {
    values.into_iter().map(str::to_owned).collect()
}

fn names<T>(all: &[T], id: impl Fn(&T) -> &'static str) -> String {
    all.iter().map(id).collect::<Vec<_>>().join(", ")
}

/// The order and the filters the parameters ask.
fn query_of(params: &Params) -> Result<TargetsQuery, Problem> {
    let (sort, descending) = match params.one(SORT_PARAM)? {
        None => (Dimension::BlastRadius, true),
        Some(asked) => {
            let (name, descending) = asked
                .strip_prefix('-')
                .map_or((asked, false), |name| (name, true));
            let dimension = Dimension::parse(name).ok_or_else(|| {
                Problem::invalid_parameter(
                    SORT_PARAM,
                    &format!(
                        "not a dimension; one of: {}, with a leading `-` for the greatest first",
                        names(&Dimension::ALL, |dimension| dimension.id())
                    ),
                )
            })?;
            (dimension, descending)
        }
    };
    let labels = params
        .all("label")
        .into_iter()
        .filter(|label| !label.is_empty())
        .map(|label| {
            LabelId::parse(label).ok_or_else(|| {
                Problem::invalid_parameter(
                    "label",
                    &format!(
                        "not a label; one of: {}",
                        names(&LabelId::ALL, |label| label.id())
                    ),
                )
            })
        })
        .collect::<Result<Vec<_>, _>>()?;
    let q = match params.one(Q_PARAM)? {
        Some(text) if text.chars().count() > MAX_Q_CHARS => {
            return Err(Problem::invalid_parameter(
                Q_PARAM,
                &format!("at most {MAX_Q_CHARS} characters"),
            ));
        }
        text => text.map(str::to_owned),
    };
    Ok(TargetsQuery {
        sort,
        descending,
        kinds: owned(params.all("kind")),
        systems: owned(params.all("system")),
        domains: owned(params.all("domain")),
        owners: owned(params.all("owner")),
        labels,
        platform: PlatformFilter::All,
        q,
    })
}

/// The snapshot and the position a request starts from: those of its cursor, or the
/// snapshot it pins, else the one served, from the first row.
fn start(
    state: &AppState,
    params: &Params,
    cursor: Option<&str>,
) -> Result<(Pinned, Option<Cursor>), Problem> {
    let Some(cursor) = cursor else {
        return Ok((pinned_of(state, params)?, None));
    };
    let cursor = Cursor::decode(cursor)?;
    if let Some(pinned) = params.one(SNAPSHOT_PARAM)?
        && pinned != cursor.snapshot.as_str()
    {
        return Err(Problem::invalid_parameter(
            CURSOR_PARAM,
            "the cursor was issued for another snapshot than `snapshot` names",
        ));
    }
    let pinned = state
        .held(&cursor.snapshot)
        .ok_or(ProblemKind::CursorGone)?;
    Ok((pinned, Some(cursor)))
}

/// The targets of a snapshot, one page of rows at a time.
///
/// Every Component, API and Resource of the dependency projection with its metrics, ranks
/// and labels. A blast radius is an upper bound over declared dependencies. `data.targets`
/// is the page, `data.matched` counts the rows of every page together and `data.nextCursor`
/// is present when more rows follow. `data.groups` holds only the cycles and islands the
/// labels of the rows of the page name, each with a sample of its members; the labels of a
/// dependency edge are in the dossier of either end. `data.facets` gives, for `kind`,
/// `system`, `domain`, `owner` and `label`, each value with the number of targets of the
/// whole snapshot that have it, whatever the filters of the request. The values of one
/// filter are alternatives and the filters combine conjunctively; a filter selects rows
/// and changes no value, rank or population.
#[utoipa::path(
    get,
    path = "/api/v1/targets",
    operation_id = "listTargets",
    tag = "analysis",
    params(TargetsParams, SnapshotParam),
    responses(
        (status = 200, description = "One page of the targets document, in the envelope of its snapshot: at most `limit` rows.", body = Envelope<TargetsPage>),
        Invalid,
        Missing,
        CursorGone,
        Refused
    )
)]
pub(crate) async fn list(
    _ready: Ready,
    State(state): State<AppState>,
    params: Params,
) -> Result<Response, Problem> {
    let page = PageParams::of(&params)?;
    let query = query_of(&params)?;
    let (pinned, cursor) = start(&state, &params, page.cursor.as_deref())?;
    respond::off_the_executor(move || {
        let report = targets::report(&pinned.snapshot, &pinned.analysis, &query);
        // The list a cursor belongs to: the order and the filters, as the document states
        // them.
        let list = list_digest(&serde_json::to_string(&report.data.query).unwrap_or_default());
        let rows = report.data.targets.len();
        let offset = match cursor {
            None => 0,
            // A cursor is issued only where a row follows.
            Some(cursor) if cursor.list == list && cursor.offset < rows => cursor.offset,
            Some(_) => {
                return Err(Problem::invalid_parameter(
                    CURSOR_PARAM,
                    "the cursor was issued for another order or other filters; start again \
                     without a cursor",
                ));
            }
        };
        let end = offset.saturating_add(page.limit).min(rows);
        let mut report = targets::page(report, &pinned.analysis, offset, page.limit);
        report.data.next_cursor = (end < rows).then(|| {
            Cursor {
                snapshot: pinned.id().clone(),
                list,
                offset: end,
            }
            .encode()
        });
        Ok(respond::json(&pinned, &pinned.stamped(report)))
    })
    .await?
}

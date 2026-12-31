//! What the handlers read of the proposals directory (spec `http-api`, "Proposals directory is
//! optional and only read"): the whole of it, at each request that needs it, so that a file added
//! or changed is seen without a restart. Nothing is written, locked or kept.
//!
//! No path comes from a request: an id is compared with the ids that were read.

use std::path::Path;

use super::extract::echo;
use super::problem::{Problem, ProblemKind};
use super::respond;
use super::state::AppState;
use crate::proposal::directory::{DirectoryError, StoredProposal, StoredProposals, read_directory};

/// The name of the parameter that names a stored proposal.
pub const ID_PARAM: &str = "id";

/// Runs `work` on what the proposals directory holds, `None` when none is configured, on a thread
/// that serves no request.
///
/// # Errors
///
/// What `work` refuses, and a `500` when the directory cannot be read. Why goes to the log.
pub async fn read<T: Send + 'static>(
    state: &AppState,
    work: impl FnOnce(Option<&StoredProposals>) -> Result<T, Problem> + Send + 'static,
) -> Result<T, Problem> {
    let place = state.proposals_place().await;
    let directory = state.proposals_dir().map(Path::to_path_buf);
    respond::off_the_executor(move || {
        // Kept until the work is done, even when the request was given up.
        let _place = place;
        let stored = directory.as_deref().map(read_directory).transpose()?;
        Ok(work(stored.as_ref()))
    })
    .await?
    .map_err(|error: DirectoryError| {
        tracing::error!(reason = %error, "the proposals directory cannot be read");
        Problem::from(ProblemKind::Internal)
    })?
}

/// The stored proposal of this id.
///
/// # Errors
///
/// A `404`: no directory is configured, or no file, or several, have this id.
pub fn find<'a>(
    stored: Option<&'a StoredProposals>,
    id: &str,
) -> Result<&'a StoredProposal, Problem> {
    let missing = |why: String| Problem::new(ProblemKind::ProposalNotStored).with_detail(why);
    let stored =
        stored.ok_or_else(|| missing("no proposals directory is configured".to_owned()))?;
    if let Some(found) = stored
        .proposals
        .iter()
        .find(|stored| stored.proposal.id == id)
    {
        return Ok(found);
    }
    let why = if stored.duplicates.iter().any(|duplicate| duplicate.id == id) {
        "several stored files have the id"
    } else {
        "no stored file that can be read has the id"
    };
    Err(missing(format!("{why} `{}`", echo(id))))
}

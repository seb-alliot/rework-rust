//! How many automations already followed one another when something happens: closing a
//! ticket tells of a ticket closed, which may start the same automation again, for ever. The
//! number goes along with each event, and the engine stops past a few.
//!
//! `packages/core/src/eventCascade.ts` is its other side. It holds for one task: what is
//! spawned from it starts again from zero, unless it is put back with [`at`].
use runique::prelude::tokio;

tokio::task_local! {
    static DEPTH: u32;
}

/// Zero out of any automation.
pub fn current() -> u32 {
    DEPTH.try_with(|depth| *depth).unwrap_or_default()
}

/// Does `work` as what comes from `depth` automations in a row.
pub fn at<F: Future>(depth: u32, work: F) -> impl Future<Output = F::Output> {
    DEPTH.scope(depth, work)
}

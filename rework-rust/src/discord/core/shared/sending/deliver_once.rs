//! What must be sent once, although two bots, or two passes of a task, may see it due at
//! the same moment (`apps/bot/src/utils/deliverOnce.ts`).
use runique::{
    chrono::TimeDelta,
    prelude::{DbErr, NaiveDateTime, tracing},
};

use crate::checks::failures::Failed;

/// Past this delay, what still fails is given up.
const RETRIED_FOR: TimeDelta = TimeDelta::minutes(10);

/// What became of it in this pass.
#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Outcome {
    Sent,
    /// Another pass has it, or it couldn't be kept for this one.
    Left,
    /// It failed, and is due again.
    TriedAgain,
    GivenUp,
}

pub struct Delivery<'a> {
    /// As the journal names it.
    pub label: &'a str,
    pub due_at: NaiveDateTime,
    pub now: NaiveDateTime,
}

impl Delivery<'_> {
    /// Keeps it for this pass (`claim`, `false` when another one has it), sends it, and
    /// gives it back when it failed, for the next minute to try again. A failure is told
    /// in the journal: it doesn't stop the others.
    pub async fn make(
        &self,
        claim: impl Future<Output = Result<bool, DbErr>>,
        send: impl Future<Output = Result<(), Failed>>,
        release: impl Future<Output = Result<(), DbErr>>,
    ) -> Outcome {
        let label = self.label;
        match claim.await {
            Ok(true) => {}
            Ok(false) => return Outcome::Left,
            Err(error) => {
                tracing::error!(%error, label, "réservation impossible");
                return Outcome::Left;
            }
        }
        let Err(failure) = send.await else {
            return Outcome::Sent;
        };
        if self.now - self.due_at >= RETRIED_FOR {
            tracing::error!(%failure, label, "envoi abandonné");
            return Outcome::GivenUp;
        }
        tracing::warn!(%failure, label, "envoi en échec, nouvel essai à la prochaine minute");
        if let Err(error) = release.await {
            tracing::error!(%error, label, "envoi non rendu, il ne sera pas réessayé");
            return Outcome::GivenUp;
        }
        Outcome::TriedAgain
    }
}

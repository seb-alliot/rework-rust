//! What is looked at again and again: one that fails leaves the others their turn.
// Bot: events/crons.ts, `raid-protection-tick` and `raid-protection-locks-renew`.
use runique::prelude::*;

use crate::{
    captcha::{overdue, reminders},
    raid_mode, renewals,
    voice_captcha::leftovers,
};
use discord_shared::checks::failures::Failed;

pub async fn every_minute(engine: &AEngine) -> Result<(), Failed> {
    let stranded = overdue::free_stranded(engine).await;
    let late = overdue::end_overdue(engine).await;
    let raids = raid_mode::end_overdue(engine).await;
    let voices = leftovers::close_once(engine).await;
    stranded.and(late).and(raids).and(voices)
}

pub async fn every_hour(engine: &AEngine) -> Result<(), Failed> {
    let locks = renewals::renew(engine).await;
    let reminders = reminders::send_due(engine).await;
    locks.and(reminders)
}

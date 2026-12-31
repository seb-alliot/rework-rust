//! A thanks from a member to another, however it was given: what may refuse it, the vote,
//! then what it brings.
// Bot: reputationActions.ts, `recordRep`, and reputationService.ts, `giveRep`.
mod guards;
mod rewards;
mod vote;

pub(crate) use vote::lock_receiver;

use runique::prelude::*;

use super::kept_settings::KeptSettings;
use base_bot::told::{
    business_events::{BusinessEvent, announce},
    live_updates::{self, tell_pages},
};

pub struct Thanks {
    pub giver_id: String,
    pub receiver_id: String,
    pub is_for_a_bot: bool,
    pub reason: Option<String>,
    pub channel_id: Option<String>,
    /// The message it is for.
    pub message_id: Option<String>,
    /// The emoji it was given with, as the settings write it.
    pub reaction_emoji: Option<String>,
}

/// Why a thanks doesn't count, with the number of the settings it goes past.
#[derive(Clone, Copy)]
pub enum Refusal {
    ToOneself,
    ToABot,
    DailyLimit(i32),
    AlreadyToday,
    /// In days, like those below.
    Cooldown(i32),
    ChannelExcluded,
    GiverExcluded,
    ReceiverExcluded,
    AccountTooNew(i32),
    MemberTooNew(i32),
}

pub enum Outcome {
    /// With all the points the receiver has now.
    Given(i64),
    Refused(Refusal),
}

/// Records the thanks. The roles, the announcement and the gains follow aside: they talk
/// to Discord, and who thanked waits for an answer.
pub async fn give(engine: &AEngine, guild_id: &str, thanks: Thanks) -> Result<Outcome, DbErr> {
    if thanks.giver_id == thanks.receiver_id {
        return Ok(Outcome::Refused(Refusal::ToOneself));
    }
    if thanks.is_for_a_bot {
        return Ok(Outcome::Refused(Refusal::ToABot));
    }
    let settings = KeptSettings::read(engine, guild_id).await?;
    if let Some(refusal) = guards::refusal(guild_id, &thanks, &settings).await {
        return Ok(Outcome::Refused(refusal));
    }
    let vote = match vote::write(&engine.db, guild_id, &thanks, &settings).await? {
        Ok(vote) => vote,
        Err(refusal) => return Ok(Outcome::Refused(refusal)),
    };

    tell_pages(guild_id, live_updates::REPUTATION);
    let given = BusinessEvent::ReputationGiven {
        vote_id: vote.id.clone(),
        giver_id: thanks.giver_id.clone(),
        receiver_id: thanks.receiver_id.clone(),
        reason: thanks.reason.clone(),
        channel_id: thanks.channel_id.clone(),
        message_id: thanks.message_id.clone(),
        total: vote.after,
        before: vote.before,
        after: vote.after,
    };
    announce(guild_id, &given);
    let after = vote.after;
    let (engine, guild_id) = (engine.clone(), guild_id.to_string());
    tokio::spawn(async move {
        rewards::follow(&engine, &guild_id, &thanks, &vote, &settings).await;
    });
    Ok(Outcome::Given(after))
}

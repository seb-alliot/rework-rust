//! The time spent in voice: the minutes of each stay, and the stays themselves, which the
//! planning of the staff and the search for double accounts read.
//!
//! When a member entered is known from the events alone ([`voice_moves`]). Of who was
//! already in voice when the bot started, the stay isn't counted.
mod account_sessions;
mod staff_sessions;
pub mod together;

use runique::prelude::{NaiveDateTime, tokio, tracing};
use twilight_model::gateway::event::Event;

use crate::{
    consent,
    members::bots,
    waiting::{Moment, count},
};
use discord_shared::{checks::failures::Failed, module::Heard, voices::voice_moves};

/// A member who went from a channel to another, or from or to none.
struct Passage<'a> {
    guild_id: &'a str,
    member_id: &'a str,
    left: Option<&'a str>,
    entered: Option<&'a str>,
    /// Since when they were in the one they left, if it is known.
    there_since: Option<NaiveDateTime>,
    at: NaiveDateTime,
}

pub async fn on_voice(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::VoiceStateUpdate(state)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if state.member.as_ref().is_some_and(|member| member.user.bot) {
        bots::remember(state.user_id.get());
        return Ok(());
    }
    let left = heard.voice_before.as_deref();
    let Some(told) = voice_moves::told_by(state, left) else {
        return Ok(());
    };
    let (member_id, entered) = (state.user_id.to_string(), state.channel_id);
    let entered = entered.map(|id| id.to_string());
    let passage = Passage {
        guild_id,
        member_id: &member_id,
        left,
        entered: entered.as_deref(),
        there_since: told.there_since,
        at: told.at,
    };
    count_minutes(heard, &passage).await;
    // The settings of the statistics don't rule these two, only the module does.
    let db = &heard.engine.db;
    let (staff, accounts) = tokio::join!(
        staff_sessions::follow(db, &passage),
        account_sessions::follow(db, &passage),
    );
    if let Err(error) = staff {
        tracing::error!(%error, guild_id, member_id, "session vocale du staff non enregistrée");
    }
    if let Err(error) = accounts {
        tracing::warn!(%error, guild_id, member_id, "passage en vocal non enregistré");
    }
    Ok(())
}

/// The whole minutes spent in the channel left, on the day they end.
async fn count_minutes(heard: &Heard, passage: &Passage<'_>) {
    let ids = (
        heard.event.guild_id().map(|id| id.get()),
        passage.member_id.parse::<u64>().ok(),
        passage.left.and_then(|id| id.parse::<u64>().ok()),
    );
    let ((Some(guild), Some(member), Some(channel)), Some(since)) = (ids, passage.there_since)
    else {
        return;
    };
    let minutes = i32::try_from((passage.at - since).num_minutes()).unwrap_or(0);
    if minutes <= 0 || !consent::is_given(&heard.engine, passage.guild_id).await {
        return;
    }
    let moment = Moment::at(passage.at);
    count(&heard.engine, |waiting| {
        let day = waiting.server_day(guild, moment);
        day.voice_minutes += minutes;
        day.voice_sessions += 1;
        waiting.server_hour(guild, moment).voice_minutes += minutes;
        waiting.member_day(guild, member, moment).voice_minutes += minutes;
        let day = waiting.channel_day(guild, channel, moment);
        day.voice_minutes += minutes;
    });
}

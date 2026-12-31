//! Writing as long as one is in voice, as members come and go.
use runique::prelude::{HashSet, tracing};

use base_discord::{DiscordError, requests::changes::Target};
use discord_shared::voices::voice;
use guild_temp_voice::{
    open,
    writing::{
        Leaving, Origin, WRITES_NO_MORE, WRITES_WHILE_PRESENT, WriteMode, entered, left, repair,
        writes,
    },
};

use crate::{
    around::Around,
    channel::{OnDiscord, held::may_everyone_write},
    gathering, turns,
};

/// Someone came in the channel or left it. What counts is where they are once their turn
/// comes, not what the event said: received twice or late, it does no harm.
pub async fn settle(guild_id: &str, channel_id: &str, member_id: &str) {
    let Some(waiting) = gathering::add(format!("presence:{channel_id}"), member_id) else {
        return;
    };
    let _turn = turns::wait_for_channel(channel_id).await;
    let mut read = None;
    for member_id in waiting {
        let settled = settle_one(guild_id, channel_id, &member_id, &mut read).await;
        if let Err(error) = settled {
            tracing::warn!(%error, channel_id, member_id, "écriture du membre en vocal non réglée");
        }
    }
}

/// `read` is the channel, only asked for when a rule may have to be written.
async fn settle_one(
    guild_id: &str,
    channel_id: &str,
    member_id: &str,
    read: &mut Option<OnDiscord>,
) -> Result<(), DiscordError> {
    let Some(open) = open::read(channel_id) else {
        return Ok(());
    };
    // Without a mode set, the one in fact is never that of being in voice.
    let mode = open.write_mode.unwrap_or(WriteMode::Everyone);
    let member = Target::Member(member_id);
    if voice::place_of(guild_id, member_id).as_deref() != Some(channel_id) {
        let Some(leaving) = left(&open, mode, member_id) else {
            return Ok(());
        };
        let channel = now(read, guild_id, channel_id).await?;
        if channel.try_to_write(member, WRITES_NO_MORE).await && leaving == Leaving::Forget {
            open::change(channel_id, |open| open.origins.forget(member_id));
        }
        return Ok(());
    }
    if mode != WriteMode::InVoice || open.write_exceptions.contains_key(member_id) {
        return Ok(());
    }
    let channel = now(read, guild_id, channel_id).await?;
    if let Some(origin) = entered(&open, &channel.rules, mode, member_id)
        && channel.try_to_write(member, WRITES_WHILE_PRESENT).await
    {
        open::change(channel_id, |open| open.origins.mark(member_id, origin));
    }
    Ok(())
}

async fn now<'a>(
    read: &'a mut Option<OnDiscord>,
    guild_id: &str,
    channel_id: &str,
) -> Result<&'a mut OnDiscord, DiscordError> {
    let channel = match read.take() {
        Some(channel) => channel,
        None => OnDiscord::read(guild_id, channel_id).await?,
    };
    Ok(read.insert(channel))
}

/// Puts right what the bot missed while it was away: it no longer knows who writes for
/// being there. Within the turn of the channel, already in memory.
pub async fn put_right(
    around: &Around,
    channel_id: &str,
    present: &HashSet<String>,
) -> Result<(), DiscordError> {
    let Some(open) = open::read(channel_id) else {
        return Ok(());
    };
    let mut channel = OnDiscord::read(&around.guild_id, channel_id).await?;
    let may_everyone_write = may_everyone_write(around.server(), &channel.rules);
    let mode = WriteMode::in_fact(&open, &channel.rules, may_everyone_write);
    let repair = repair(&open, &channel.rules, mode, present);

    for member_id in &repair.to_take_back {
        let member = Target::Member(member_id);
        if channel.try_to_write(member, WRITES_NO_MORE).await {
            open::change(channel_id, |open| open.origins.forget(member_id));
        }
    }
    let mut to_mark = repair.to_mark;
    for member_id in repair.to_write {
        // The owner may write already.
        let writes_already = writes(channel.rules.of(&member_id)) == Some(true);
        let member = Target::Member(&member_id);
        if writes_already || channel.try_to_write(member, WRITES_WHILE_PRESENT).await {
            to_mark.push(member_id);
        }
    }
    open::change(channel_id, |open| {
        for member_id in &to_mark {
            open.origins.mark(member_id, Origin::Presence);
        }
    });
    Ok(())
}

//! What the bot does before it posts a panel: it lets itself in the channel, which may be
//! closed to it on a server closed to everyone.
// Bot: channelAccess.ts, `ensureBotCanPost`.
use super::permissions::{
    EMBED_LINKS, MANAGE_ROLES, READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL,
};
use crate::{
    DiscordError,
    requests::changes::Target,
    server_content::{
        channel_rules::{self, RuleChange},
        channels::Found,
        server,
    },
};

const NEEDED: u128 = VIEW_CHANNEL | SEND_MESSAGES | EMBED_LINKS | READ_MESSAGE_HISTORY;

/// Why the bot can't post there.
#[derive(Debug)]
pub enum NoAccess {
    /// It may not change the rules of a channel: only who manages the server can let
    /// it in.
    MayNotOpen,
    Discord(DiscordError),
}

impl From<DiscordError> for NoAccess {
    fn from(error: DiscordError) -> Self {
        Self::Discord(error)
    }
}

/// Lets the bot post in the channel of the server `guild_id`. Asks nothing when it
/// already can, nor for a thread, which has no rules of its own.
pub async fn open_to_bot(guild_id: &str, channel: &Found, reason: &str) -> Result<(), NoAccess> {
    if channel.is_thread() {
        return Ok(());
    }
    let mut known = server::server(guild_id).await?;
    let is_known = (*known)
        .as_ref()
        .is_some_and(|server| server.channel(&channel.id).is_some());
    // A channel made just now isn't in what was read before.
    if !is_known {
        known = server::read_again(guild_id).await?;
    }
    let bot_id = server::bot_id().await?;
    let bot = server::member(guild_id, &bot_id).await?;
    let (Some(server), Some(bot)) = (&*known, &*bot) else {
        return Ok(());
    };
    if server.allows(&channel.id, bot, NEEDED) {
        return Ok(());
    }
    if !server.grants(bot, MANAGE_ROLES) {
        return Err(NoAccess::MayNotOpen);
    }
    let change = RuleChange {
        allow: NEEDED,
        ..RuleChange::default()
    };
    let now = channel.rule_of(&bot_id);
    channel_rules::change(&channel.id, Target::Member(&bot_id), now, change, reason).await?;
    Ok(())
}

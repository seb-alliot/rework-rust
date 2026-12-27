//! Telling the bot what this server just wrote, when its process keeps that in
//! memory or copies it to Discord. The bot then does what its own route did
//! after the same write.
use runique::prelude::{Duration, Serialize, tokio, tracing};

/// The words a server refuses: kept in memory, copied to Discord's AutoMod and
/// shown on the pages open.
pub const BANNED_WORDS: &str = "banned_words";
/// The emojis and stickers a server refuses: kept in memory and shown on the
/// pages open.
pub const EMOJI_BANS: &str = "emoji_bans";
/// The settings and the rules about the tags members display: kept in memory
/// and shown on the pages open.
pub const TAG_AUTOMOD: &str = "tag_automod";
/// What the staff decided about suspected double accounts: the bot learns from
/// it, and keeps what it learnt in memory.
pub const DETECTION_DECISIONS: &str = "detection_decisions";
/// Two accounts confirmed to be one member's: the bot gives them the same clan
/// on Discord. Told with `user1Id` and `user2Id`.
pub const LINKED_ACCOUNTS: &str = "linked_accounts";
/// A server joined or left a network: the bot keeps in memory which servers
/// share their data.
pub const NETWORK_SCOPE: &str = "network_scope";
/// A server's plan changed: the bot publishes the commands of the modules it
/// opens, and stops a custom bot the plan no longer covers.
pub const PLAN: &str = "plan";

const LONGEST_WAIT: Duration = Duration::from_secs(5);

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Write<T> {
    guild_id: String,
    what: &'static str,
    about: T,
}

/// Tells the bot without waiting for it: the write is already saved, and a bot
/// that isn't running has nothing in memory.
pub fn tell_bot(guild_id: &str, written: &'static str) {
    tell_bot_about(guild_id, written, ());
}

/// The same with what the bot needs to know about the write.
pub fn tell_bot_about(
    guild_id: &str,
    written: &'static str,
    about: impl Serialize + Send + Sync + 'static,
) {
    let told = Write {
        guild_id: guild_id.to_string(),
        what: written,
        about,
    };
    tokio::spawn(async move {
        if let Err(why) = super::send_to_bot_and_wait("data-changed", &told, LONGEST_WAIT).await {
            tracing::warn!(written, why, "bot non prévenu d'une écriture");
        }
    });
}

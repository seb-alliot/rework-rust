//! The journal Discord keeps of who did what on a server.
use runique::{
    chrono::TimeDelta,
    prelude::{Deserialize, Utc},
};

use crate::{
    DiscordError,
    requests::{api::as_bot, checked_id},
};
use base_writing::format::created_at_of_id;

/// What was done, under Discord's numbers.
#[derive(Clone, Copy)]
pub enum Kind {
    ChannelDeleted = 12,
    MemberKicked = 20,
    MemberBanned = 22,
    BotAdded = 28,
    EmojiAdded = 60,
    MessageDeleted = 72,
    ThreadDeleted = 112,
}

#[derive(Deserialize)]
pub struct Entry {
    id: String,
    /// Who did it.
    pub user_id: Option<String>,
    /// To whom, or to what.
    pub target_id: Option<String>,
    #[serde(default)]
    options: Option<Options>,
}

#[derive(Deserialize)]
struct Options {
    #[serde(default)]
    channel_id: Option<String>,
}

impl Entry {
    /// Whether it was written less than `lately` ago.
    pub fn is_within(&self, lately: TimeDelta) -> bool {
        let written_at = created_at_of_id(&self.id);
        written_at.is_some_and(|written_at| Utc::now().naive_utc() - written_at < lately)
    }

    /// Where it was done, when it is about messages.
    pub fn channel_id(&self) -> Option<&str> {
        self.options.as_ref()?.channel_id.as_deref()
    }
}

/// The last entries of this kind, the latest first; a hundred at the most.
pub async fn last(guild_id: &str, kind: Kind, most: u8) -> Result<Vec<Entry>, DiscordError> {
    #[derive(Deserialize)]
    struct Journal {
        audit_log_entries: Vec<Entry>,
    }

    let guild_id = checked_id(guild_id)?;
    let kind = kind as u8;
    let path = format!("/guilds/{guild_id}/audit-logs?action_type={kind}&limit={most}");
    let journal: Journal = as_bot(&path).await?;
    Ok(journal.audit_log_entries)
}

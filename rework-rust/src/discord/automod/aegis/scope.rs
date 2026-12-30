//! Whether AegisAI looks at what is written somewhere, and whom it leaves alone. The same
//! for a message just written and for an old one.
// Bot: aegis.module.ts, `inScope`, `isExempt`.
use runique::prelude::*;

use super::{settings::Settings, tickets};
use crate::message_filters::settings::filters_of;
use base_discord::{
    rights::permissions::ADMINISTRATOR,
    server_content::server::{Member, Server, kind},
};
use guild_automod::rule_simulation::is_covered;

/// Where a message is. An archived thread isn't among the channels of the server: what is
/// known of it is said here.
pub struct Place<'a> {
    pub server: &'a Server,
    pub channel_id: &'a str,
    pub kind: u8,
    pub parent_id: Option<&'a str>,
}

impl<'a> Place<'a> {
    pub fn of(server: &'a Server, channel_id: &'a str) -> Self {
        let channel = server.channel(channel_id);
        Self {
            server,
            channel_id,
            kind: channel.map_or(kind::TEXT, |channel| channel.kind),
            parent_id: channel.and_then(|channel| channel.parent_id()),
        }
    }

    fn is_thread(&self) -> bool {
        matches!(
            self.kind,
            kind::ANNOUNCEMENT_THREAD | kind::PUBLIC_THREAD | kind::PRIVATE_THREAD
        )
    }

    /// The channel a thread was opened in, or the channel itself.
    pub fn counted_in(&self) -> &'a str {
        let parent = self.parent_id.filter(|_| self.is_thread());
        parent.unwrap_or(self.channel_id)
    }

    /// As the page sets it. A ticket has a setting of its own, whatever its channel.
    pub async fn is_looked_at(&self, db: &ADb, settings: &Settings) -> Result<bool, DbErr> {
        let is_voice = matches!(self.kind, kind::VOICE | kind::STAGE);
        if settings.analyze_messages
            && (settings.analyze_threads || !self.is_thread())
            && (settings.analyze_voice_chats || !is_voice)
        {
            return Ok(true);
        }
        Ok(settings.analyze_tickets
            && tickets::is_one(db, self.server.id(), self.channel_id).await?)
    }

    /// Whether the filters of the messages, or AegisAI, leave the channel alone.
    pub async fn is_left_alone(&self, db: &ADb, settings: &Settings) -> Result<bool, DbErr> {
        let filters = filters_of(db, self.server.id()).await?;
        let lists = [&filters.bypass_channels, &settings.exempt_channel_ids];
        Ok(lists.into_iter().flatten().any(|free| {
            is_covered(self.server, self.channel_id, free)
                || is_covered(self.server, self.counted_in(), free)
        }))
    }
}

/// Whether the member is left alone, wherever they write: an administrator, or one of the
/// roles chosen.
pub async fn is_member_left_alone(
    db: &ADb,
    server: &Server,
    member: &Member,
    settings: &Settings,
) -> Result<bool, DbErr> {
    if server.grants(member, ADMINISTRATOR) {
        return Ok(true);
    }
    let filters = filters_of(db, server.id()).await?;
    let mut roles = [&filters.bypass_roles, &settings.exempt_role_ids]
        .into_iter()
        .flatten()
        .flatten();
    Ok(roles.any(|role| member.has_role(role)))
}

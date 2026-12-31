//! The channels of the staff's own server that hear about the community's: which one an
//! alert goes to, and posting it there.
// Bot: staffServerService.ts, `getStaffServerNotifyChannel` and what mirrors to it.
use runique::prelude::*;

use super::language;
use base_discord::{
    requests::messages::{Embed, Message, post},
    server_content::{channels, server},
};
use entities_team::staff_server_link as link;

/// Whether the server is the staff's own one: nothing meant for the community is done there.
pub async fn is_staff_server(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let links = search!(link::Entity => StaffGuildId eq guild_id, Enabled eq true);
    Ok(links.count(db).await? > 0)
}

/// What the staff's server is told, each in the channel its link names.
#[derive(Clone, Copy)]
pub enum Alert {
    /// The journal of the moderation.
    Moderation,
    SanctionReport,
    /// A report on a member of the staff.
    InternalReport,
    Recruitment,
    Offboarding,
    /// The journal of the link, where the automatic answers are copied.
    Journal,
}

impl Alert {
    fn column(self) -> link::Column {
        match self {
            Self::Moderation => link::Column::ModlogMirrorChannelId,
            Self::SanctionReport => link::Column::SanctionReportChannelId,
            Self::InternalReport => link::Column::InternalReportChannelId,
            Self::Recruitment => link::Column::RecruitmentAlertChannelId,
            Self::Offboarding => link::Column::OffboardingAlertChannelId,
            Self::Journal => link::Column::StaffLogChannelId,
        }
    }
}

/// The channel of the staff's server for `alert`, a text one but for the journal; `None` without a link, without a
/// channel chosen for it, or once that channel is gone.
pub async fn channel_for(db: &ADb, guild_id: &str, alert: Alert) -> Result<Option<String>, DbErr> {
    let column = alert.column();
    let chosen = search!(link::Entity => MainGuildId eq guild_id, Enabled eq true, asc CreatedAt)
        .filter(column.is_not_null())
        .filter(column.ne(""))
        .into_select()
        .select_only()
        .columns([link::Column::StaffGuildId, column])
        .into_tuple::<(String, String)>()
        .one(db)
        .await?;
    let Some((staff_guild_id, channel_id)) = chosen else {
        return Ok(None);
    };
    let found = match channels::read(&channel_id).await {
        Ok(found) => found,
        Err(error) => {
            tracing::warn!(%error, "salon du serveur staff non lu");
            None
        }
    };
    let is_theirs = found.is_some_and(|channel| {
        let fits = match alert {
            Alert::Journal => channel.takes_messages(),
            _ => channel.is_text(),
        };
        fits && channel.guild_id.as_deref() == Some(staff_guild_id.as_str())
    });
    Ok(is_theirs.then_some(channel_id))
}

/// Posts `embed` in the staff's server, signed with the name of the community's unless it
/// has a foot already. What it tells about is already done: a failure is only logged.
pub async fn tell(db: &ADb, guild_id: &str, alert: Alert, mut embed: Embed) {
    let channel_id = match channel_for(db, guild_id, alert).await {
        Ok(Some(channel_id)) => channel_id,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%error, "serveur staff non prévenu");
            return;
        }
    };
    if embed.footer.is_none() {
        let server = server::server(guild_id).await.ok();
        let name = server.as_deref().and_then(Option::as_ref);
        let name = name.map_or(guild_id, |server| server.name.as_str());
        let lang = language::spoken_on(db, guild_id).await;
        embed.footer = Some(lang.get("bot.x9_ss_from_guild").replace("{name}", name));
    }
    if let Err(error) = post(&channel_id, &Message::embed(embed)).await {
        tracing::warn!(%error, "serveur staff non prévenu");
    }
}

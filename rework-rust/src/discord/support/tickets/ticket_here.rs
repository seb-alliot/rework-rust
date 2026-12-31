//! The ticket acted on, with the settings of the server it was opened on: neither the main
//! one of the network, nor the one of the staff where it may be answered.
use runique::prelude::{ADb, DbErr};
use twilight_model::guild::Permissions;

use super::answers;
use base_database::server_part::ServerPart;
use discord_shared::{checks::failures::Failed, sending::calls::Call};
use entities_support::ticket::Model;
use guild_tickets::{
    cycle::{finding, staff_work::roles::handling_roles},
    setup::settings::TicketSettings,
};

pub struct TicketHere {
    pub ticket: Model,
    pub settings: TicketSettings,
    /// The roles that handle it on the server it is acted on from.
    staff_roles: Vec<String>,
}

impl TicketHere {
    /// The ticket a button or a form names. Tells who asked when there is none, with the
    /// text `unknown` ([`answers`]), and gives `None`.
    pub async fn named(
        call: &Call,
        ticket_id: &str,
        unknown: &str,
    ) -> Result<Option<Self>, Failed> {
        let Some(guild_id) = known_server(call, "y3_ticket_no_config").await? else {
            return Ok(None);
        };
        let ticket = finding::by_id(&call.engine.db, guild_id, ticket_id).await?;
        Self::or_told(call, guild_id, ticket, unknown).await
    }

    /// The ticket of the channel `/ticket` is typed in. A thread is refused, as always.
    pub async fn of_command(call: &Call) -> Result<Option<Self>, Failed> {
        let Some(guild_id) = known_server(call, "c7_ticket_err_no_guild_config").await? else {
            return Ok(None);
        };
        let channel_id = call.channel_ids.first().map_or("", String::as_str);
        let ticket = finding::in_channel(&call.engine.db, guild_id, channel_id).await?;
        let ticket = ticket.filter(|ticket| ticket.channel_id.as_deref() == Some(channel_id));
        Self::or_told(call, guild_id, ticket, answers::UNKNOWN_TO_COMMAND).await
    }

    async fn or_told(
        call: &Call,
        guild_id: &str,
        ticket: Option<Model>,
        unknown: &str,
    ) -> Result<Option<Self>, Failed> {
        let here = match ticket {
            Some(ticket) => Self::seen_from(&call.engine.db, guild_id, ticket).await?,
            None => None,
        };
        if here.is_none() {
            answers::tell_text(call, unknown).await?;
        }
        Ok(here)
    }

    /// The ticket already found, acted on from the server `guild_id`: for what no member
    /// asked, such as a message. `None` when its server has no settings.
    pub async fn seen_from(db: &ADb, guild_id: &str, ticket: Model) -> Result<Option<Self>, DbErr> {
        let Some(settings) = TicketSettings::of_server(db, finding::home_of(&ticket)).await? else {
            return Ok(None);
        };
        let staff_roles = handling_roles(db, &settings, &ticket, guild_id).await?;
        Ok(Some(Self {
            ticket,
            settings,
            staff_roles,
        }))
    }

    /// Whether who asked handles the ticket.
    pub fn is_staff(&self, call: &Call) -> bool {
        self.is_handled_by(&call.role_ids, is_admin(call))
    }

    /// The same for a member with these roles, who `administers` the server or not.
    pub fn is_handled_by(&self, role_ids: &[String], administers: bool) -> bool {
        administers || self.staff_roles.iter().any(|role| role_ids.contains(role))
    }

    pub fn is_opener(&self, call: &Call) -> bool {
        self.ticket.user_id == call.user_id
    }
}

/// Whether who asked administers the server. `Call::is_privileged` also counts those who
/// only manage it, whom the tickets don't let in.
pub fn is_admin(call: &Call) -> bool {
    let permissions = call.member.as_ref().and_then(|member| member.permissions);
    permissions.is_some_and(|permissions| permissions.contains(Permissions::ADMINISTRATOR))
}

/// The server, `None` once told with the text `unknown` that the bot doesn't know it.
async fn known_server<'a>(call: &'a Call, unknown: &str) -> Result<Option<&'a str>, Failed> {
    let guild_id = call.guild_id.as_deref();
    let guild_id = guild_id.filter(|_| call.settings.is_some());
    if guild_id.is_none() {
        answers::tell_text(call, unknown).await?;
    }
    Ok(guild_id)
}

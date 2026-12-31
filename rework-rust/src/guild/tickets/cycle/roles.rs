//! Who does what on a type of ticket. Read again each time: a role added later
//! counts for the tickets already open.
// Bot: ticketRoles.ts.
use runique::prelude::{serde_json::Value, *};

use super::finding;
use crate::setup::settings::TicketSettings;
use base_database::server_part::ServerPart;
use entities_support::ticket;
use entities_team::staff_server_link;

pub struct TicketRoles {
    /// Who handles the type: its roles, else the ones of the server.
    pub staff: Vec<String>,
    /// Who sees and handles it too.
    pub supervisors: Vec<String>,
    /// Who is mentioned when one opens.
    pub ping: Vec<String>,
    /// The only ones who may open the type; everyone when there is none.
    pub openers: Vec<String>,
}

impl TicketRoles {
    /// `kept` is the role written on the ticket itself: it comes first.
    pub fn of(settings: &TicketSettings, type_id: Option<&str>, kept: Option<&str>) -> Self {
        let types = settings.ticket_types.as_ref().and_then(Value::as_array);
        let kind = type_id.filter(|id| !id.is_empty()).and_then(|type_id| {
            let is_it = |kind: &&Value| kind["id"].as_str() == Some(type_id);
            types.and_then(|types| types.iter().find(is_it))
        });

        let mut handling = Vec::new();
        add(&mut handling, of_type(kind, "staffRoleId"));
        add(&mut handling, of_type(kind, "staffRoleIds"));
        if handling.is_empty() {
            add(&mut handling, settings.ticket_staff_role_id.as_deref());
            add(
                &mut handling,
                listed(settings.ticket_staff_role_ids.as_ref()),
            );
        }

        let mut staff = Vec::new();
        add(&mut staff, kept);
        add(&mut staff, handling.iter().map(String::as_str));

        let mut supervisors = Vec::new();
        add(
            &mut supervisors,
            listed(settings.ticket_supervisor_role_ids.as_ref()),
        );
        add(&mut supervisors, of_type(kind, "supervisorRoleIds"));

        let mut ping = Vec::new();
        add(&mut ping, of_type(kind, "pingRoleIds"));
        if ping.is_empty() {
            add(&mut ping, listed(settings.ticket_ping_role_ids.as_ref()));
        }
        if ping.is_empty() {
            match kept {
                Some(kept) => add(&mut ping, [kept]),
                None => ping = handling,
            }
        }

        let mut openers = Vec::new();
        add(&mut openers, of_type(kind, "openerRoleIds"));
        Self {
            staff,
            supervisors,
            ping,
            openers,
        }
    }

    /// Whether a member with these roles may open the type.
    pub fn may_open<'a>(&self, mut roles: impl Iterator<Item = &'a str>) -> bool {
        let allowed = [&self.openers, &self.staff, &self.supervisors];
        self.openers.is_empty()
            || roles.any(|role| allowed.iter().any(|ids| ids.iter().any(|id| id == role)))
    }
}

/// The roles the channel of a ticket is open to, the moderators included.
// Bot: ticketRoles.ts, `ticketAccessRoleIds`.
pub fn access_roles(
    settings: &TicketSettings,
    type_id: Option<&str>,
    kept: Option<&str>,
) -> Vec<String> {
    let TicketRoles {
        staff: mut roles,
        supervisors,
        ..
    } = TicketRoles::of(settings, type_id, kept);
    add(&mut roles, supervisors.iter().map(String::as_str));
    add(&mut roles, settings.moderator_role_id.as_deref());
    roles
}

/// The roles that handle the ticket on the server `guild_id`; `settings` are those of its
/// own server. Who administers `guild_id` does too: who calls looks at it.
// Bot: ticketService.ts, `canManageTicket`, which read the roles of the server of the staff
// in the settings of that server, where there are none.
pub async fn handling_roles(
    db: &ADb,
    settings: &TicketSettings,
    ticket: &ticket::Model,
    guild_id: &str,
) -> Result<Vec<String>, DbErr> {
    let type_id = ticket.ticket_type_id.as_deref();
    let mut roles = access_roles(settings, type_id, ticket.staff_role_id.as_deref());
    if ticket.staff_server_guild_id.as_deref() == Some(guild_id) {
        let link = search!(staff_server_link::Entity =>
            MainGuildId eq finding::home_of(ticket), StaffGuildId eq guild_id, Enabled eq true)
        .first(db)
        .await?;
        let role = link
            .as_ref()
            .and_then(|link| link.simple_staff_role_id.as_deref());
        add(&mut roles, role);
    }
    Ok(roles)
}

/// Whether a member with these roles handles the ticket of the channel, or any ticket of the
/// server where the channel is none's.
pub async fn is_ticket_staff(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
    role_ids: &[String],
) -> Result<bool, DbErr> {
    let ticket = finding::in_channel(db, guild_id, channel_id).await?;
    // The thread of a ticket follows the server, as in the TypeScript bot.
    let ticket = ticket.filter(|ticket| ticket.channel_id.as_deref() == Some(channel_id));
    let settings_of = ticket.as_ref().map_or(guild_id, finding::home_of);
    let Some(settings) = TicketSettings::of_server(db, settings_of).await? else {
        return Ok(false);
    };
    let roles = match &ticket {
        Some(ticket) => handling_roles(db, &settings, ticket, guild_id).await?,
        None => access_roles(&settings, None, None),
    };
    Ok(roles.iter().any(|role| role_ids.contains(role)))
}

/// The mentions of these roles, `None` without any.
pub fn mentions(roles: &[String]) -> Option<String> {
    let mentions: Vec<String> = roles.iter().map(|id| format!("<@&{id}>")).collect();
    (!mentions.is_empty()).then(|| mentions.join(" "))
}

/// Adds the identifiers `found` holds, once each, the empty ones left out.
fn add<'a>(ids: &mut Vec<String>, found: impl IntoIterator<Item = &'a str>) {
    for id in found {
        if !id.trim().is_empty() && !ids.iter().any(|known| known == id) {
            ids.push(id.to_string());
        }
    }
}

/// The identifiers under `key` of a ticket type: one, or a list.
fn of_type<'a>(kind: Option<&'a Value>, key: &str) -> Vec<&'a str> {
    match kind.map(|kind| &kind[key]) {
        Some(Value::String(id)) => vec![id.as_str()],
        Some(Value::Array(ids)) => ids.iter().filter_map(Value::as_str).collect(),
        _ => Vec::new(),
    }
}

fn listed(ids: Option<&Vec<String>>) -> impl Iterator<Item = &str> {
    ids.into_iter().flatten().map(String::as_str)
}

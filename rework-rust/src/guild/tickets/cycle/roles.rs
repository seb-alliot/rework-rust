//! Who does what on a type of ticket. Read again each time: a role added later
//! counts for the tickets already open.
// Bot: ticketRoles.ts.
use runique::prelude::{serde_json::Value, *};

use crate::setup::settings::TicketSettings;
use entities_support::ticket;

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
    pub(crate) fn of(settings: &TicketSettings, type_id: Option<&str>, kept: Option<&str>) -> Self {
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
pub(crate) fn access_roles(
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

/// Whether a member with these roles handles the ticket of the channel, or any ticket of the
/// server where the channel is none's.
pub async fn is_ticket_staff(
    db: &ADb,
    guild_id: &str,
    channel_id: &str,
    role_ids: &[String],
) -> Result<bool, DbErr> {
    let Some(settings) = TicketSettings::of(db, guild_id).await? else {
        return Ok(false);
    };
    let ticket = search!(ticket::Entity => GuildId eq guild_id, ChannelId eq channel_id)
        .first(db)
        .await?;
    let type_id = ticket
        .as_ref()
        .and_then(|ticket| ticket.ticket_type_id.as_deref());
    let kept = ticket
        .as_ref()
        .and_then(|ticket| ticket.staff_role_id.as_deref());
    let roles = access_roles(&settings, type_id, kept);
    Ok(roles.iter().any(|role| role_ids.contains(role)))
}

/// The mentions of these roles, `None` without any.
pub(crate) fn mentions(roles: &[String]) -> Option<String> {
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

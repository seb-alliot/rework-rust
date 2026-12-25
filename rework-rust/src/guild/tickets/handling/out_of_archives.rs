//! `POST /tickets/{ticket_id}/unarchive`: an archived ticket comes back among
//! the closed ones, its channel open to the staff again.
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{Lang, t},
    utils::aliases::ADb,
};

use super::one_ticket::{Actor, TicketInPath, find_ticket, ticket_as_json};
use crate::{
    enter,
    records::journal::{self, Event},
};
use base::{
    bot::told::live_updates::{self, tell_pages},
    cache::shared_with_bot::forget_server_at_once,
    common::{database::db::now, web::response::Failure},
    discord::{
        requests::{
            changes::Target,
            messages::{self, Embed},
        },
        rights::permissions,
        server_content::{
            channels::{self, Found},
            server::{self, kind},
        },
    },
};
use entities_servers::guild;
use entities_support::ticket::{self, TicketStatus};
use guild_core::access::InGuild;

/// How the member is named when their session has no name.
const UNNAMED: &str = "Staff";

/// What Discord lets a channel's name hold.
const LONGEST_NAME: usize = 100;

/// What the staff may do in the channel of a ticket.
const STAFF_RIGHTS: u128 = permissions::VIEW_CHANNEL
    | permissions::SEND_MESSAGES
    | permissions::READ_MESSAGE_HISTORY
    | permissions::EMBED_LINKS
    | permissions::ATTACH_FILES;

/// What a channel's name starts with, by the state of its ticket.
const STATES: [&str; 4] = ["ticket-", "fermé-", "fermer-", "archive-"];

/// The settings of the server that say where a ticket goes and who works on it.
struct Settings {
    types: Option<Value>,
    staff_role: Option<String>,
    staff_roles: Option<Vec<String>>,
    supervisors: Option<Vec<String>>,
    moderators: Option<String>,
    category: Option<String>,
}

/// `POST /tickets/{ticket_id}/unarchive`. For administrators.
pub async fn unarchive(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(TicketInPath { ticket_id }): Path<TicketInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let ticket = find_ticket(db, &data_id, ticket_id).await?;
    // The bot hides why: its own reasons aren't written for the member.
    if ticket.status != TicketStatus::Archived {
        return Err(unarchive_failure());
    }
    let Some(settings) = settings_of(db, &ticket.guild_id).await? else {
        return Err(unarchive_failure());
    };
    let session = &member.session;
    let actor = Actor::signed_in(&session.user_id, &session.username, UNNAMED);

    // Bot: ticketLifecycleService.ts, `unarchiveTicket`.
    let lang = journal::spoken(&engine, &ticket.guild_id).await;
    let channel_id = ticket.channel_id.as_ref().or(ticket.thread_id.as_ref());
    let channel = match channel_id {
        Some(channel_id) => channels::read(channel_id).await.ok().flatten(),
        None => None,
    };
    if let Some(channel) = channel.filter(Found::is_text) {
        open_again(&channel, &ticket, &settings, &actor, &lang).await;
    }

    let mut closed: ticket::ActiveModel = ticket.into();
    closed.status = Set(TicketStatus::Closed);
    closed.archived_by_id = Set(None);
    closed.archived_by_name = Set(None);
    closed.archived_at = Set(None);
    closed.archived_from_category_id = Set(None);
    let ticket = closed.update(db).await?;

    forget_server_at_once(&engine, &member.guild_id).await;
    tell_pages(&ticket.guild_id, live_updates::TICKETS);
    journal::tell_ticket_event(
        &engine,
        &member.guild_id,
        &ticket,
        &actor,
        Event::Unarchived,
    )
    .await;
    Ok(Json(json!({ "success": true, "ticket": ticket_as_json(&ticket) })).into_response())
}

// Bot: ticketLifecycleService.ts, `prisma.guild.findUnique` of the ticket's server.
async fn settings_of(db: &ADb, guild_id: &str) -> Result<Option<Settings>, DbErr> {
    type Line = (
        Option<Value>,
        Option<String>,
        Option<Vec<String>>,
        Option<Vec<String>>,
        Option<String>,
        Option<String>,
    );
    let line: Option<Line> = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::TicketTypes,
            guild::Column::TicketStaffRoleId,
            guild::Column::TicketStaffRoleIds,
            guild::Column::TicketSupervisorRoleIds,
            guild::Column::ModeratorRoleId,
            guild::Column::TicketCategoryId,
        ])
        .into_tuple()
        .one(db)
        .await?;
    Ok(line.map(
        |(types, staff_role, staff_roles, supervisors, moderators, category)| Settings {
            types,
            staff_role,
            staff_roles,
            supervisors,
            moderators,
            category,
        },
    ))
}

/// Puts the channel back where it was, opens it to the staff, renames it and
/// says so there. Each step may fail without stopping the others.
async fn open_again(
    channel: &Found,
    ticket: &ticket::Model,
    settings: &Settings,
    actor: &Actor<'_>,
    lang: &Lang,
) {
    let said = |key: &str| {
        let key = format!("bot.y5_ticketLifecycleService_{key}");
        lang.get(&key).into_owned()
    };
    let home = ticket
        .archived_from_category_id
        .as_ref()
        .or(ticket.category_id.as_ref())
        .or(settings.category.as_ref())
        .filter(|home| !home.is_empty());
    if let Some(home) = home.filter(|home| channel.parent_id.as_ref() != Some(*home)) {
        let category = channels::read(home).await.ok().flatten();
        if category.is_some_and(|category| category.kind == kind::CATEGORY) {
            let reason = said("audit_unarchived_by").replace("{user}", actor.username);
            if let Err(error) = channels::move_under(&channel.id, home, &reason).await {
                tracing::warn!(%error, "ticket désarchivé non déplacé");
            }
        }
    }

    // Only the roles the server still has.
    let server = match &channel.guild_id {
        Some(guild_id) => server::server(guild_id).await.ok(),
        None => None,
    };
    if let Some(server) = server.as_deref().and_then(Option::as_ref) {
        for role_id in staff_of(settings, ticket) {
            if !server.roles.iter().any(|role| role.id == role_id) {
                continue;
            }
            let role = Target::Role(&role_id);
            if let Err(error) = channels::allow(channel, role, STAFF_RIGHTS).await {
                tracing::warn!(%error, role_id, "ticket désarchivé non rouvert à un rôle");
            }
        }
    }

    let name = closed_name(&channel.name);
    if let Err(error) = channels::rename(&channel.id, &name, &said("audit_unarchived")).await {
        tracing::warn!(%error, "ticket désarchivé non renommé");
    }

    let embed = Embed {
        title: said("unarchived_title"),
        description: Some(said("unarchived_desc").replace("{user}", actor.id)),
        color: journal::PRIMARY,
        fields: Vec::new(),
        footer: Some(journal::message_footer(&ticket.id)),
        timestamp: journal::timestamp(now()),
    };
    let button = |action: &str, label: String, style: u8, emoji: &str| {
        json!({
            "type": 2,
            "style": style,
            "custom_id": format!("ticket:{action}:{}", ticket.id),
            "label": label,
            "emoji": { "name": emoji },
        })
    };
    // Styles: 3 is green, 2 is grey.
    let buttons = [
        button("reopen", said("button_reopen"), 3, "🔓"),
        button("archive", said("button_archive"), 2, "📦"),
    ];
    let message = json!({
        "embeds": [embed.written()],
        "components": [{ "type": 1, "components": buttons }],
        "allowed_mentions": { "parse": [] },
    });
    if let Err(error) = messages::send(&channel.id, &message).await {
        tracing::warn!(%error, "désarchivage non annoncé dans le ticket");
    }
}

/// The name of the channel of a closed ticket, whatever state it showed.
// Bot: ticketLifecycleService.ts, `activeChannelName`.
fn closed_name(current: &str) -> String {
    let state = STATES.iter().find_map(|state| current.strip_prefix(state));
    let name = format!("fermé-{}", state.unwrap_or(current));
    name.chars().take(LONGEST_NAME).collect()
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

/// The roles the channel of the ticket is open to: who handles its type, who
/// supervises, and the moderators.
// Bot: ticketRoles.ts, `ticketAccessRoleIds`.
fn staff_of(settings: &Settings, ticket: &ticket::Model) -> Vec<String> {
    let types = settings.types.as_ref().and_then(Value::as_array);
    let kind = ticket.ticket_type_id.as_ref().and_then(|type_id| {
        let is_it = |kind: &&Value| kind["id"].as_str() == Some(type_id);
        types.and_then(|types| types.iter().find(is_it))
    });

    // The type's own roles, else the server's.
    let mut handling = Vec::new();
    add(&mut handling, of_type(kind, "staffRoleId"));
    add(&mut handling, of_type(kind, "staffRoleIds"));
    if handling.is_empty() {
        add(&mut handling, settings.staff_role.as_deref());
        add(&mut handling, listed(settings.staff_roles.as_ref()));
    }

    // The role kept on the ticket comes first.
    let mut roles = Vec::new();
    add(&mut roles, ticket.staff_role_id.as_deref());
    add(&mut roles, handling.iter().map(String::as_str));
    add(&mut roles, listed(settings.supervisors.as_ref()));
    add(&mut roles, of_type(kind, "supervisorRoleIds"));
    add(&mut roles, settings.moderators.as_deref());
    roles
}

fn unarchive_failure() -> Failure {
    let why = t("api.unexpected_error");
    Failure::refused(StatusCode::BAD_REQUEST, &why)
}

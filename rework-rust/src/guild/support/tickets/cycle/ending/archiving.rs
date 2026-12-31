//! Putting a ticket away and taking it back: nothing is removed, the channel is only
//! read-only among the archives.
// Bot: ticketLifecycleService.ts, `archiveTicket` and `unarchiveTicket`.
use runique::{prelude::*, translation::Lang};

use crate::{
    cycle::{
        Actor, NotDone,
        channel::{state_names::name_for, ticket_channel},
        embed,
        ending::transcript_writing,
        finding::home_of,
        forget_archives, forget_automations, said, said_with, settings_of,
        single_change::change,
        staff_work::roles::access_roles,
    },
    records::journal::{self, Event, message_footer},
    setup::settings::TicketSettings,
};
use base_database::db::now;
use base_discord::{
    requests::{
        changes::Target,
        messages::{
            Embed, Message,
            components::{Button, Component, Style},
        },
    },
    rights::permissions::{
        ATTACH_FILES, EMBED_LINKS, READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL,
    },
    server_content::{
        channel_rules::{self, NewRule},
        channels::{self, Found},
        server::{self, Server, kind},
    },
};
use entities_support::ticket::{ActiveModel, Model, TicketStatus};

/// What the staff may do in the channel of a ticket.
pub(in crate::cycle) const STAFF_RIGHTS: u128 =
    VIEW_CHANNEL | SEND_MESSAGES | READ_MESSAGE_HISTORY | EMBED_LINKS | ATTACH_FILES;

const READ_ONLY: u128 = VIEW_CHANNEL | READ_MESSAGE_HISTORY;

/// Archives the ticket, its transcript written again: things may have been said since
/// it was closed.
pub async fn archive(engine: &AEngine, ticket: Model, actor: &Actor<'_>) -> Result<Model, NotDone> {
    let lang = journal::spoken(engine, home_of(&ticket)).await;
    let refused = |why: &str| Err(NotDone::Failed(why.to_string()));
    match ticket.status {
        TicketStatus::Archived => return refused("ticket déjà archivé"),
        TicketStatus::Pending | TicketStatus::Queued | TicketStatus::Rejected => {
            return refused("une demande sans salon ne s'archive pas");
        }
        _ => {}
    }
    let settings = settings_of(engine, home_of(&ticket), &lang, "y3_ticket_no_config").await?;

    let channel = match ticket_channel::place_of(&ticket) {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    let channel = channel.filter(Found::is_text);
    let category_id = channel.as_ref().and_then(|found| found.parent_id.clone());

    let now = now();
    let closed_at = ticket.closed_at.unwrap_or(now);
    let closed_by = ticket.closed_by_id.clone();
    let closed_by = closed_by.unwrap_or_else(|| actor.id.to_string());
    let closed_by_name = ticket.closed_by_name.clone();
    let closed_by_name = closed_by_name.unwrap_or_else(|| actor.username.to_string());
    let archived = ActiveModel {
        status: Set(TicketStatus::Archived),
        archived_by_id: Set(Some(actor.id.to_string())),
        archived_by_name: Set(Some(actor.username.to_string())),
        archived_at: Set(Some(now)),
        archived_from_category_id: Set(category_id),
        closed_at: Set(Some(closed_at)),
        closed_by_id: Set(Some(closed_by)),
        closed_by_name: Set(Some(closed_by_name)),
        ..<ActiveModel as Default>::default()
    };
    // Written first: of two people at once, one puts the channel away.
    let Some(mut ticket) = change(&engine.db, &ticket, archived).await? else {
        return refused("ticket changé entre-temps");
    };
    if let Some(channel) = channel {
        let written = transcript_writing::write(&engine.db, &channel, &ticket, &settings).await;
        put_away(&channel, &ticket, &settings, actor, &lang).await;
        match written {
            Ok(written) => {
                let mut kept: ActiveModel = ticket.clone().into();
                kept.transcript_id = Set(Some(written.clone()));
                kept.update(&engine.db).await?;
                ticket.transcript_id = Some(written);
            }
            Err(why) => tracing::error!(%why, "ticket archivé sans transcription"),
        }
    }

    let address = ticket.transcript_id.as_deref();
    let address = address.map(transcript_writing::address_of);
    let log_channel = settings.ticket_log_channel_id.as_deref();
    let archived = Event::Archived(address.as_deref());
    journal::tell(log_channel, &lang, &ticket, actor, archived).await;
    Ok(ticket)
}

/// Makes the channel read-only, moves it among the archives and says so there. Each step
/// may fail without stopping the others.
async fn put_away(
    channel: &Found,
    ticket: &Model,
    settings: &TicketSettings,
    actor: &Actor<'_>,
    lang: &Lang,
) {
    let by = [("user", actor.username)];
    let reason = said_with(lang, "y5_ticketLifecycleService_audit_archived_by", &by);
    // Without the roles of the server, a role removed since would have Discord refuse
    // all the rules at once.
    if let Some(guild_id) = &channel.guild_id
        && let Ok(server) = server::server(guild_id).await
        && let Some(server) = (*server).as_ref()
    {
        let rules = archived_rules(guild_id, server, ticket, settings);
        let done = channel_rules::replace_all(&channel.id, rules, &reason).await;
        ticket_channel::log_failure(done, "permissions d'archive");
    }
    if let Some(category_id) = settings.ticket_archive_category_id.as_deref() {
        move_to(channel, category_id, &reason).await;
    }
    ticket_channel::rename_later(
        channel.id.clone(),
        name_for("archive-", &channel.name),
        said(lang, "y5_ticketLifecycleService_audit_archived"),
    );

    let told = Embed {
        footer: Some(message_footer(&ticket.id)),
        ..embed(
            said(lang, "y5_ticketLifecycleService_archived_title"),
            said_with(
                lang,
                "y5_ticketLifecycleService_archived_desc",
                &[("user", actor.id)],
            ),
            journal::WARNING,
        )
    };
    let button = button(ticket, lang, "unarchive", Style::Success, "📤");
    let message = Message::embed(told).with_components(vec![Component::buttons(vec![button])]);
    ticket_channel::post(&channel.id, &message).await;
}

/// Nobody writes any more, the staff still reads; who opened the ticket too, when the
/// server lets them.
// Bot: ticketLifecycleService.ts, `buildArchivePermissionOverwrites`.
fn archived_rules(
    guild_id: &str,
    server: &Server,
    ticket: &Model,
    settings: &TicketSettings,
) -> Vec<NewRule> {
    let hidden = VIEW_CHANNEL | SEND_MESSAGES;
    let (allow, deny) = if settings.ticket_archive_keep_opener_view {
        (READ_ONLY, SEND_MESSAGES)
    } else {
        (0, hidden)
    };
    let mut rules = vec![
        // The role of everyone has the identifier of the server.
        NewRule::new(Target::Role(guild_id), 0, hidden),
        NewRule::new(Target::Member(&ticket.user_id), allow, deny),
    ];
    for role_id in roles_there(server, ticket, settings) {
        let role = Target::Role(&role_id);
        rules.push(NewRule::new(role, READ_ONLY, SEND_MESSAGES));
    }
    rules
}

/// The roles the ticket is open to, among those the server still has.
pub(in crate::cycle) fn roles_there(
    server: &Server,
    ticket: &Model,
    settings: &TicketSettings,
) -> Vec<String> {
    let (type_id, kept) = (
        ticket.ticket_type_id.as_deref(),
        ticket.staff_role_id.as_deref(),
    );
    let mut roles = access_roles(settings, type_id, kept);
    roles.retain(|id| server.roles.iter().any(|role| role.id == *id));
    roles
}

/// Moves the channel under a category that is one, its own rules staying.
async fn move_to(channel: &Found, category_id: &str, reason: &str) {
    if category_id.is_empty() || channel.parent_id.as_deref() == Some(category_id) {
        return;
    }
    let category = ticket_channel::read(category_id).await;
    if category.is_some_and(|category| category.kind == kind::CATEGORY) {
        let done = channels::move_under(&channel.id, category_id, reason).await;
        ticket_channel::log_failure(done, "catégorie");
    } else {
        tracing::warn!(category_id, "catégorie de tickets introuvable");
    }
}

fn button(ticket: &Model, lang: &Lang, action: &str, style: Style, emoji: &str) -> Button {
    let label = said(lang, &format!("y5_ticketLifecycleService_button_{action}"));
    Button::new(style, format!("ticket:{action}:{}", ticket.id), label).with_emoji(emoji)
}

/// Takes the ticket back among the closed ones. Who calls tells the journal.
pub async fn unarchive(
    engine: &AEngine,
    ticket: Model,
    actor: &Actor<'_>,
) -> Result<Model, NotDone> {
    if ticket.status != TicketStatus::Archived {
        return Err(NotDone::Failed("ticket pas archivé".to_string()));
    }
    let lang = journal::spoken(engine, home_of(&ticket)).await;
    let settings = settings_of(engine, home_of(&ticket), &lang, "y3_ticket_no_config").await?;
    let channel = match ticket_channel::place_of(&ticket) {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    let mut closed = ActiveModel {
        status: Set(TicketStatus::Closed),
        ..<ActiveModel as Default>::default()
    };
    forget_archives(&mut closed);
    forget_automations(&mut closed);
    let taken_back = change(&engine.db, &ticket, closed).await?;
    let missed = || NotDone::Failed("ticket changé entre-temps".to_string());
    let taken_back = taken_back.ok_or_else(missed)?;
    if let Some(channel) = channel.filter(Found::is_text) {
        // As it was read: it still says where the channel comes from.
        take_back(&channel, &ticket, &settings, actor, &lang).await;
    }
    Ok(taken_back)
}

/// Puts the channel back where it was, opens it to the staff, renames it and says so
/// there. Each step may fail without stopping the others.
async fn take_back(
    channel: &Found,
    ticket: &Model,
    settings: &TicketSettings,
    actor: &Actor<'_>,
    lang: &Lang,
) {
    let homes = [
        &ticket.archived_from_category_id,
        &ticket.category_id,
        &settings.ticket_category_id,
    ];
    if let Some(home) = homes.into_iter().flatten().next() {
        let by = [("user", actor.username)];
        let reason = said_with(lang, "y5_ticketLifecycleService_audit_unarchived_by", &by);
        move_to(channel, home, &reason).await;
    }
    if let Some(guild_id) = &channel.guild_id
        && let Ok(server) = server::server(guild_id).await
        && let Some(server) = (*server).as_ref()
    {
        for role_id in roles_there(server, ticket, settings) {
            let role = Target::Role(&role_id);
            ticket_channel::set_rule(channel, role, STAFF_RIGHTS, 0).await;
        }
    }
    let closed = format!("{}-", said(lang, "y3_ticket_closed_prefix"));
    ticket_channel::rename_later(
        channel.id.clone(),
        name_for(&closed, &channel.name),
        said(lang, "y5_ticketLifecycleService_audit_unarchived"),
    );

    let told = Embed {
        footer: Some(message_footer(&ticket.id)),
        ..embed(
            said(lang, "y5_ticketLifecycleService_unarchived_title"),
            said_with(
                lang,
                "y5_ticketLifecycleService_unarchived_desc",
                &[("user", actor.id)],
            ),
            journal::PRIMARY,
        )
    };
    let buttons = vec![
        button(ticket, lang, "reopen", Style::Success, "🔓"),
        button(ticket, lang, "archive", Style::Secondary, "📦"),
    ];
    let message = Message::embed(told).with_components(vec![Component::buttons(buttons)]);
    ticket_channel::post(&channel.id, &message).await;
}

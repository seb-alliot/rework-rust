//! Passing a ticket to another type, so to another team: its channel moves, the roles
//! that read it change, and nobody has it any more.
// Bot: ticketTransferService.ts.
use runique::prelude::*;

use super::{
    Actor, NotDone, claiming, own_channel,
    panel_types::PanelType,
    roles::{TicketRoles, access_roles, mentions},
    said, said_with, settings_of, ticket_channel,
};
use crate::records::journal::{self, Event};
use base_discord::{
    requests::{
        changes::Target,
        messages::{Mentions, Message},
    },
    rights::permissions::{
        ATTACH_FILES, EMBED_LINKS, READ_MESSAGE_HISTORY, SEND_MESSAGES, VIEW_CHANNEL,
    },
    server_content::{
        channel_rules,
        channels::{self, Found},
    },
};
use base_writing::sent_values::cut_text;
use entities_support::ticket::{ActiveModel, Model, TicketStatus};

const LONGEST_REASON: usize = 300;

/// Passes the ticket to the type `type_id` of the server; `None` when there is no
/// such type.
pub async fn transfer(
    engine: &AEngine,
    ticket: Model,
    type_id: &str,
    actor: &Actor<'_>,
    reason: &str,
) -> Result<Option<Model>, NotDone> {
    let lang = journal::spoken(engine, &ticket.guild_id).await;
    let settings = settings_of(engine, &ticket.guild_id, &lang, "tkx_err_not_open").await?;
    let types = PanelType::all(&settings, &lang);
    let Some(target) = types.iter().find(|kind| kind.id == type_id) else {
        return Ok(None);
    };
    if !matches!(ticket.status, TicketStatus::Open | TicketStatus::Claimed) {
        return Err(NotDone::Refused(said(&lang, "tkx_err_not_open")));
    }
    let old_type = ticket.ticket_type_id.as_deref();
    if old_type == Some(target.id.as_str()) {
        return Err(NotDone::Refused(said(&lang, "tkx_err_same_type")));
    }

    let of_old = types.iter().find(|kind| old_type == Some(kind.id.as_str()));
    let from = ticket.ticket_type_label.clone();
    let from = from.or_else(|| of_old.map(|kind| kind.label.clone()));
    let from = from.unwrap_or_else(|| "?".to_string());
    let old_access = access_roles(&settings, old_type, ticket.staff_role_id.as_deref());
    let team = TicketRoles::of(&settings, Some(&target.id), None);
    let staff_role = team.staff.first().cloned();
    let access = access_roles(&settings, Some(&target.id), staff_role.as_deref());
    let category_id = target.category_id.clone();
    let category_id = category_id.or_else(|| settings.ticket_category_id.clone());

    // Nobody has it any more: the team it goes to decides who takes it.
    let mut passed: ActiveModel = ticket.into();
    passed.ticket_type_id = Set(Some(target.id.clone()));
    passed.ticket_type_label = Set(Some(target.label.clone()));
    if category_id.is_some() {
        passed.category_id = Set(category_id.clone());
    }
    passed.staff_role_id = Set(staff_role.clone());
    passed.status = Set(TicketStatus::Open);
    passed.claimed_by_id = Set(None);
    passed.claimed_by_name = Set(None);
    let ticket = passed.update(&engine.db).await?;

    // A ticket relayed to the server of the staff has neither these roles nor this
    // category.
    let channel = match own_channel(&ticket) {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    if let Some(channel) = channel {
        if ticket_channel::has_channel(&ticket) && !channel.is_thread() {
            let access = (old_access.as_slice(), access.as_slice());
            give_to_team(&channel, &ticket, category_id.as_deref(), access).await;
        }
        let ping = if team.ping.is_empty() {
            staff_role.into_iter().collect()
        } else {
            team.ping
        };
        let by = format!("<@{}>", actor.id);
        let values = [
            ("roles", &*mentions(&ping).unwrap_or_default()),
            ("from", &from),
            ("to", &target.label),
            ("actor", &by),
        ];
        let told = said_with(&lang, "tkx_transferred", &values);
        let mut told = told.trim().to_string();
        let reason = reason.trim();
        if !reason.is_empty() {
            let reason = [("reason", cut_text(reason, LONGEST_REASON))];
            told.push('\n');
            told.push_str(&said_with(&lang, "tkx_reason", &reason));
        }
        let message = Message::text(told).notifying(Mentions::Only {
            users: Vec::new(),
            roles: ping,
        });
        ticket_channel::post(&channel.id, &message).await;
    }

    let change = format!("{from} → {}", target.label);
    let log_channel = settings.ticket_log_channel_id.as_deref();
    let transferred = Event::Transferred(&change);
    journal::tell(log_channel, &lang, &ticket, actor, transferred).await;
    let ticket = claiming::give_to_someone(engine, ticket, &settings).await;
    Ok(Some(ticket))
}

/// Moves the channel to the category of the new team, and opens it to its roles
/// instead of those of the `old` one.
async fn give_to_team(
    channel: &Found,
    ticket: &Model,
    category_id: Option<&str>,
    (old, new): (&[String], &[String]),
) {
    let category_id = category_id.filter(|id| channel.parent_id.as_deref() != Some(*id));
    if let Some(category_id) = category_id.filter(|id| !id.is_empty()) {
        let moved = channels::move_under(&channel.id, category_id, "").await;
        ticket_channel::log_failure(moved, "catégorie");
    }
    for role_id in old.iter().filter(|id| !new.contains(id)) {
        let removed = channel_rules::remove(&channel.id, role_id, "").await;
        ticket_channel::log_failure(removed, "accès retiré");
    }
    let reads = VIEW_CHANNEL | READ_MESSAGE_HISTORY | EMBED_LINKS | ATTACH_FILES;
    let (allow, deny) = if ticket.lock_until_claim {
        (reads, SEND_MESSAGES)
    } else {
        (reads | SEND_MESSAGES, 0)
    };
    for role_id in new {
        ticket_channel::set_rule(channel, Target::Role(role_id), allow, deny).await;
    }
}

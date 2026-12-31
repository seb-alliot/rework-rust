//! The channel or the thread of a ticket removed by hand: the ticket would stay open for good
//! with no place to write in, and count among those of its member.
// Bot: ticketService.ts, `decideOrphanedTicket` and `markTicketOrphaned`.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::Condition};
use twilight_model::gateway::event::Event;

use super::is_under_way;
use crate::{TICKETS, channels_without_ticket::may_hold_ticket};
use base_database::db::now;
use base_discord::{
    DiscordError,
    server_content::{
        audit_log::{self, Kind},
        server::{self, bot_id},
    },
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    module::Heard,
    server::servers::ran_lately,
};
use entities_support::ticket::{ActiveModel, Column, Entity, Model, TicketStatus};
use guild_tickets::{
    cycle::{finding, staff_work::buttons::is_kept},
    records::journal,
};

const LAST_ENTRIES: u8 = 5;
/// Past that, the entry is about something else.
const MATCH_SECONDS: i64 = 10;

/// Who removed the place, as the journal of Discord says.
struct Remover {
    id: String,
    name: String,
}

pub async fn on_place_removed(heard: &Heard) -> Result<(), Failed> {
    let Some(guild_id) = heard.guild_id.as_deref() else {
        return Ok(());
    };
    // Bot: only the channels were followed, not the ticket that is a thread.
    let (place_id, kind) = match &heard.event {
        Event::ChannelDelete(removed) => (removed.id.to_string(), Kind::ChannelDeleted),
        Event::ThreadDelete(removed) => (removed.id.to_string(), Kind::ThreadDeleted),
        _ => return Ok(()),
    };
    let engine = &heard.engine;
    let db = &engine.db;
    if !may_hold_ticket(db, &place_id).await? {
        return Ok(());
    }
    let ticket = finding::in_channel(db, guild_id, &place_id).await?;
    let Some(ticket) = ticket.filter(is_under_way) else {
        return Ok(());
    };
    let home = finding::home_of(&ticket);
    if !ran_lately(engine, home, TICKETS).await? {
        return Ok(());
    }

    let remover = remover_of(guild_id, kind, &place_id).await;
    let remover = remover.unwrap_or_else(|error| {
        tracing::warn!(%error, guild_id, "auteur de la suppression d'un ticket illisible");
        None
    });
    // What the bot removes, it writes down itself.
    if let Some(remover) = &remover
        && bot_id().await.is_ok_and(|bot_id| bot_id == remover.id)
    {
        return Ok(());
    }
    let lang = journal::spoken(engine, home).await;
    let author = match &remover {
        Some(remover) => format!("{} ({})", remover.name, remover.id),
        None => said(lang, "y3_ticket_orphan_unknown"),
    };
    let key = if is_kept(&ticket) {
        "y3_ticket_orphan_by_locked"
    } else {
        "y3_ticket_orphan_by"
    };
    let removed_by = said_with(lang, key, &[("author", &author)]);
    let remover_id = remover.map(|remover| remover.id);
    if mark(db, &ticket, &place_id, remover_id, removed_by).await? {
        log(&ticket, &place_id, &author);
    }
    Ok(())
}

/// `None` without a recent entry about this place.
async fn remover_of(
    guild_id: &str,
    kind: Kind,
    place_id: &str,
) -> Result<Option<Remover>, DiscordError> {
    let entries = audit_log::last(guild_id, kind, LAST_ENTRIES).await?;
    let entry = entries.into_iter().find(|entry| {
        entry.target_id.as_deref() == Some(place_id)
            && entry.is_within(TimeDelta::seconds(MATCH_SECONDS))
    });
    let Some(id) = entry.and_then(|entry| entry.user_id) else {
        return Ok(None);
    };
    let member = server::member(guild_id, &id).await.ok();
    let member = member.as_deref().and_then(Option::as_ref);
    let name = member.map_or_else(|| id.clone(), |member| member.user.tag());
    Ok(Some(Remover { id, name }))
}

/// `false` when the ticket changed meanwhile, or was deleted.
async fn mark(
    db: &ADb,
    ticket: &Model,
    place_id: &str,
    remover_id: Option<String>,
    removed_by: String,
) -> Result<bool, DbErr> {
    let mut orphan = ActiveModel {
        status: Set(TicketStatus::Orphaned),
        closed_at: Set(Some(now())),
        closed_by_id: Set(remover_id),
        closed_by_name: Set(Some(removed_by)),
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    };
    if ticket.channel_id.as_deref() == Some(place_id) {
        orphan.channel_id = Set(None);
    }
    if ticket.thread_id.as_deref() == Some(place_id) {
        orphan.thread_id = Set(None);
    }
    let is_there = Condition::any()
        .add(Column::ChannelId.eq(place_id))
        .add(Column::ThreadId.eq(place_id));
    let written = Entity::update_many()
        .set(orphan)
        .filter(Column::Id.eq(ticket.id.as_str()))
        .filter(Column::Status.is_in([TicketStatus::Open, TicketStatus::Claimed]))
        .filter(is_there)
        .exec(db)
        .await?;
    Ok(written.rows_affected > 0)
}

fn log(ticket: &Model, place_id: &str, author: &str) {
    let (ticket_id, guild_id) = (ticket.id.as_str(), ticket.guild_id.as_str());
    if is_kept(ticket) {
        let holder = [
            &ticket.deletion_locked_by_name,
            &ticket.deletion_locked_by_id,
        ];
        let holder = holder.into_iter().flatten().next();
        let holder = holder.map_or("inconnu", String::as_str);
        let reason = ticket.deletion_lock_reason.as_deref().unwrap_or("aucun");
        tracing::warn!(
            ticket_id,
            guild_id,
            place_id,
            author,
            holder,
            reason,
            "salon d'un ticket supprimé hors du bot, malgré le verrou : il n'agit que sur les boutons du bot"
        );
    } else {
        tracing::warn!(
            ticket_id,
            guild_id,
            place_id,
            author,
            "salon d'un ticket supprimé hors du bot"
        );
    }
}

//! Reminding a member of a ticket where nobody has written for long.
// Bot: ticketService.ts, `checkTicketInactivity`.
use std::sync::{Mutex, MutexGuard};

use runique::{chrono::TimeDelta, prelude::*, sea_orm::Condition, translation::Lang};

use super::{Followed, followed};
use base_database::db::now;
use base_discord::{
    Refusal,
    requests::messages::{self, Mentions, Message, Page},
    rights::{
        bot_rights,
        permissions::{
            READ_MESSAGE_HISTORY, SEND_MESSAGES, SEND_MESSAGES_IN_THREADS, VIEW_CHANNEL,
        },
    },
    server_content::{channels::Found, server},
};
use base_locks::LockAnyway;
use base_writing::format::{created_at_of_id, filled};
use discord_shared::language::{said, said_with};
use entities_servers::guild;
use entities_support::ticket::{ActiveModel, Column, Entity, Model};
use guild_tickets::{
    cycle::{
        channel::ticket_channel,
        limits::{panel_types::Mode, pauses},
    },
    records::journal,
    setup::settings::TicketSettings,
};

/// The tickets closed to the bot already told in the logs: they come back at every pass
/// until it is let in again.
static OUT_OF_REACH: LazyLock<Mutex<HashSet<String>>> = LazyLock::new(Mutex::default);

fn out_of_reach() -> MutexGuard<'static, HashSet<String>> {
    OUT_OF_REACH.lock_anyway()
}

fn log_out_of_reach(ticket: &Model, channel_id: &str, why: &str) {
    if out_of_reach().insert(ticket.id.clone()) {
        let ticket_id = ticket.id.as_str();
        tracing::warn!(
            ticket_id,
            channel_id,
            why,
            "relance d'inactivité impossible"
        );
    }
}

pub(super) async fn remind_members(engine: &AEngine) -> Result<(), DbErr> {
    let asked = Condition::all().add(guild::Column::TicketInactivityEnabled.eq(true));
    // A ticket in private messages has a thread only, which its member doesn't see.
    let wanted = Condition::all()
        .add(Column::ChannelId.is_not_null())
        .add(Column::InactivityAlertSent.eq(false))
        .add(pauses::not_paused());
    for server in followed(engine, asked, wanted).await? {
        let Followed {
            guild_id,
            settings,
            tickets,
        } = &server;
        let lang = journal::spoken(engine, guild_id).await;
        for ticket in tickets {
            let Some(channel) = left_silent(ticket, settings.ticket_inactivity_hours).await else {
                continue;
            };
            if remind(ticket, &channel, settings, lang).await {
                out_of_reach().remove(ticket.id.as_str());
                note_reminder(&engine.db, ticket).await?;
                tracing::info!(ticket_id = %ticket.id, "relance d'inactivité envoyée");
            }
        }
    }
    Ok(())
}

/// The channel of the ticket when nobody has written there for `hours`, and its member
/// wasn't the last one to.
async fn left_silent(ticket: &Model, hours: i32) -> Option<Found> {
    let channel = ticket_channel::read(ticket.channel_id.as_deref()?).await?;
    // Bot: only looked at the text channels, and never reminded a ticket in a thread.
    let is_own_thread = channel.is_thread() && ticket.mode == Mode::Thread.name();
    if !channel.is_text() && !is_own_thread {
        return None;
    }
    let lacking = lacking_in(&channel).await;
    if !lacking.is_empty() {
        log_out_of_reach(ticket, &channel.id, &lacking.join(", "));
        return None;
    }
    let last = match messages::history(&channel.id, 1, Page::Latest).await {
        Ok(last) => last,
        // Bot: read as an empty channel, silent since the ticket was opened.
        Err(error) => {
            tracing::warn!(%error, ticket_id = %ticket.id, "dernier message du ticket illisible");
            return None;
        }
    };
    let last_at = match last.first() {
        Some(last) if last.author.id == ticket.user_id => return None,
        Some(last) => created_at_of_id(&last.id).unwrap_or(ticket.created_at),
        None => ticket.created_at,
    };
    let is_silent = now() - last_at > TimeDelta::hours(i64::from(hours));
    is_silent.then_some(channel)
}

/// What the bot lacks to read the channel and write there.
async fn lacking_in(channel: &Found) -> Vec<&'static str> {
    let Some(guild_id) = channel.guild_id.as_deref() else {
        return Vec::new();
    };
    let known = server::server(guild_id).await.ok();
    let known = known.as_deref().and_then(Option::as_ref);
    let (Some(known), Some(bot)) = (known, bot_rights::on_server(guild_id).await) else {
        return Vec::new();
    };
    // A thread put away is missing from what is known of the server; its rights are those of
    // the channel around it.
    let around = channel.parent_id.as_deref().filter(|_| channel.is_thread());
    let writing = match around {
        Some(_) => ("SendMessagesInThreads", SEND_MESSAGES_IN_THREADS),
        None => ("SendMessages", SEND_MESSAGES),
    };
    let needed = [
        ("ViewChannel", VIEW_CHANNEL),
        ("ReadMessageHistory", READ_MESSAGE_HISTORY),
        writing,
    ];
    bot.lacks_in(known, around.unwrap_or(&channel.id), &needed)
}

/// Whether the reminder was posted.
async fn remind(ticket: &Model, channel: &Found, settings: &TicketSettings, lang: Lang) -> bool {
    let written = match settings.ticket_inactivity_message.trim() {
        "" => said(lang, "ticket_default_inactivity"),
        chosen => chosen.to_string(),
    };
    let mut text = filled(written, "user", &format!("<@{}>", ticket.user_id));
    if settings.ticket_inactivity_close_enabled {
        let hours = settings.ticket_inactivity_close_hours.to_string();
        text.push('\n');
        text.push_str(&said_with(
            lang,
            "tkr_inactivity_notice",
            &[("hours", &hours)],
        ));
    }
    let message = Message::text(text).notifying(Mentions::AsWritten);
    let Err(refusal) = messages::post_or_why(&channel.id, &message).await else {
        return true;
    };
    if is_forbidden(&refusal) {
        log_out_of_reach(ticket, &channel.id, &refusal.to_string());
    } else {
        tracing::error!(%refusal, ticket_id = %ticket.id, "relance d'inactivité refusée");
    }
    false
}

/// Whether Discord refuses for want of rights: « Missing Access », « Missing Permissions ».
fn is_forbidden(refusal: &Refusal) -> bool {
    matches!(refusal.code, Some(50001 | 50013))
}

/// Only once it is posted: one refused is tried again at the next pass.
async fn note_reminder(db: &ADb, ticket: &Model) -> Result<(), DbErr> {
    let reminded = ActiveModel {
        inactivity_alert_sent: Set(true),
        inactivity_alert_at: Set(Some(now())),
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    };
    Entity::update_many()
        .set(reminded)
        .filter(Column::Id.eq(ticket.id.as_str()))
        .exec(db)
        .await?;
    Ok(())
}

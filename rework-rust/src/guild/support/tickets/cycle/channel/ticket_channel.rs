//! What the steps of a ticket do in its channel or its thread. A channel out of
//! reach never undoes a step already saved: it is logged.
use runique::{prelude::*, translation::Lang};

use crate::{
    cycle::{limits::panel_types::Mode, said, staff_work::roles::access_roles},
    setup::settings::TicketSettings,
};
use base_discord::{
    DiscordError,
    requests::{
        changes::Target,
        messages::{self, Message, Page, Posted},
    },
    rights::permissions::{SEND_MESSAGES, VIEW_CHANNEL},
    server_content::{
        channel_rules::{self, RuleChange},
        channels::{self, Found},
        server::bot_id,
        threads::{self, ThreadState},
    },
};
use entities_support::ticket::Model;

/// What Discord lets a channel's name hold.
const LONGEST_NAME: usize = 100;

/// The channel of the ticket, its thread without one.
pub fn place_of(ticket: &Model) -> Option<&str> {
    let place = ticket.channel_id.as_deref().or(ticket.thread_id.as_deref());
    place.filter(|id| !id.is_empty())
}

/// The channel or the thread as Discord tells it; `None`, logged, out of reach.
pub async fn read(channel_id: &str) -> Option<Found> {
    match channels::read(channel_id).await {
        Ok(found) => found,
        Err(error) => {
            tracing::warn!(%error, channel_id, "salon de ticket illisible");
            None
        }
    }
}

/// Logs what Discord refused of a step, which goes on.
pub(in crate::cycle) fn log_failure(done: Result<(), DiscordError>, what: &str) {
    if let Err(error) = done {
        tracing::warn!(%error, what, "étape de ticket non faite sur Discord");
    }
}

pub async fn post(channel_id: &str, message: &Message) {
    let posted = messages::post(channel_id, message).await;
    log_failure(posted.map(drop), "message");
}

/// Allows and denies to a role or a member, its other rules staying.
pub(in crate::cycle) async fn set_rule(
    channel: &Found,
    target: Target<'_>,
    allow: u128,
    deny: u128,
) {
    let change = RuleChange {
        allow,
        deny,
        unset: 0,
    };
    let now = channel.rule_of(target.id());
    let changed = channel_rules::change(&channel.id, target, now, change, "").await;
    log_failure(changed, "permissions");
}

/// Opens or closes the writing in the ticket: everybody still sees it.
// Bot: ticketService.ts, `applyTicketLockState`.
pub async fn set_writing(ticket: &Model, settings: &TicketSettings, lang: &Lang, is_locked: bool) {
    let Some(channel) = (match place_of(ticket) {
        Some(channel_id) => read(channel_id).await,
        None => None,
    }) else {
        return;
    };
    if channel.is_thread() {
        lock_thread(&channel.id, lang, is_locked).await;
        return;
    }
    if !channel.is_text() {
        return;
    }
    let (allow, deny) = if is_locked {
        (0, SEND_MESSAGES)
    } else {
        // Allowed, not left to the category: it is how the channel was made.
        (SEND_MESSAGES, 0)
    };
    set_rule(&channel, Target::Member(&ticket.user_id), allow, deny).await;
    let (type_id, kept) = (
        ticket.ticket_type_id.as_deref(),
        ticket.staff_role_id.as_deref(),
    );
    for role_id in access_roles(settings, type_id, kept) {
        set_rule(&channel, Target::Role(&role_id), allow, deny).await;
    }
}

pub(in crate::cycle) async fn lock_thread(thread_id: &str, lang: &Lang, is_locked: bool) {
    let reason = if is_locked {
        "y3_ticket_lock_wait_reason"
    } else {
        "y3_ticket_claimed_reason"
    };
    lock_for(thread_id, lang, is_locked, reason).await;
}

/// Ends the writing in the thread of a ticket that closes, or gives it back when it opens
/// again. The thread of a ticket in private messages is only the staff's: it stays.
// Bot: `closeTicket` only changed the rights of a channel; a thread has none, and its member
// went on writing in a closed ticket.
pub(in crate::cycle) async fn close_thread(
    ticket: &Model,
    thread: &Found,
    lang: &Lang,
    is_closed: bool,
) {
    if ticket.mode != Mode::Thread.name() || !thread.is_thread() {
        return;
    }
    let reason = if is_closed {
        "y3_ticket_closed_reason"
    } else {
        "y3_ticket_reopened_title"
    };
    lock_for(&thread.id, lang, is_closed, reason).await;
}

async fn lock_for(thread_id: &str, lang: &Lang, is_locked: bool, reason: &str) {
    let state = ThreadState {
        is_locked: Some(is_locked),
        is_archived: None,
    };
    let done = threads::set_state(thread_id, state, &said(lang, reason)).await;
    log_failure(done, "verrou du fil");
}

/// The name of a closed channel.
// Bot: ticketService.ts, `renameChannelToClosed`.
fn closed_name(current: &str, lang: &Lang) -> String {
    let prefix = said(lang, "y3_ticket_closed_prefix");
    let base = current.strip_prefix("ticket-").unwrap_or(current);
    cut(format!("{prefix}-{base}"))
}

/// The name of a channel opened again.
// Bot: ticketService.ts, `renameChannelToOpen`.
fn open_name(current: &str) -> String {
    let closed = ["fermé-", "fermer-", "closed-"];
    let base = closed.iter().find_map(|state| current.strip_prefix(state));
    cut(format!("ticket-{}", base.unwrap_or(current)))
}

/// Discord refuses a longer name.
pub(in crate::cycle) fn cut(name: String) -> String {
    name.chars().take(LONGEST_NAME).collect()
}

/// Names the channel after the state of its ticket, without waiting: Discord
/// allows two renamings in ten minutes for each channel.
pub(in crate::cycle) fn rename_by_state(channel: &Found, lang: &Lang, is_open: bool) {
    if !channel.is_text() {
        return;
    }
    let (name, reason) = if is_open {
        (open_name(&channel.name), "y3_ticket_reopened_title")
    } else {
        (closed_name(&channel.name, lang), "y3_ticket_closed_reason")
    };
    if name != channel.name {
        rename_later(channel.id.clone(), name, said(lang, reason));
    }
}

pub(in crate::cycle) fn rename_later(channel_id: String, name: String, reason: String) {
    tokio::spawn(async move {
        let renamed = channels::rename(&channel_id, &name, &reason).await;
        log_failure(renamed, "nom du salon");
    });
}

/// The last messages of the bot in the channel, the newest first.
pub(in crate::cycle) async fn messages_of_bot(channel_id: &str, among: u8) -> Vec<Posted> {
    let read = tokio::try_join!(messages::history(channel_id, among, Page::Latest), bot_id(),);
    match read {
        Ok((mut posted, bot_id)) => {
            posted.retain(|message| message.author.id == bot_id);
            posted
        }
        Err(error) => {
            tracing::warn!(%error, channel_id, "messages du ticket illisibles");
            Vec::new()
        }
    }
}

/// Takes the ticket away from who opened it.
pub(in crate::cycle) async fn hide_from_opener(channel: &Found, user_id: &str) {
    if channel.is_text() {
        let denied = VIEW_CHANNEL | SEND_MESSAGES;
        set_rule(channel, Target::Member(user_id), 0, denied).await;
    }
}

/// Whether a ticket of this mode lives in a channel of its own.
pub(in crate::cycle) fn has_channel(ticket: &Model) -> bool {
    ticket.mode == Mode::Channel.name()
}

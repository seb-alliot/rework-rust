//! The staff asks who opened a ticket whether it may be closed. Without an answer, it may
//! close by itself; a message of theirs in the ticket withdraws the request.
// Bot: ticketCloseRequestService.ts, `requestTicketClose`.
use runique::{chrono::TimeDelta, prelude::*};

use crate::{
    cycle::{
        Actor, NotDone, channel::ticket_channel, finding::home_of, forget_close_request,
        own_channel, said, said_with,
    },
    records::journal,
};
use base_database::db::now;
use base_discord::{
    requests::messages::{
        self, Mentions, Message,
        components::{Button, Component, Style},
    },
    server_content::channels::Found,
};
use base_writing::sent_values::cut_text;
use entities_support::ticket::{ActiveModel, Column, Entity, Model, TicketStatus};

/// The names of the two answers, each followed by the identifier of the ticket.
pub const ACCEPT: &str = "ticket:closereq_accept:";
pub const KEEP: &str = "ticket:closereq_keep:";

const LONGEST_REASON: usize = 400;
/// A week.
const MOST_HOURS: i32 = 168;

/// Asks in the ticket. Without an answer within `hours`, it closes by itself.
pub async fn ask(
    engine: &AEngine,
    ticket: &Model,
    actor: &Actor<'_>,
    reason: Option<&str>,
    hours: Option<i32>,
) -> Result<(), NotDone> {
    let lang = journal::spoken(engine, home_of(ticket)).await;
    let refused = |key: &str| Err(NotDone::Refused(said(&lang, key)));
    if !matches!(ticket.status, TicketStatus::Open | TicketStatus::Claimed) {
        return refused("tkr_err_not_open");
    }
    let channel = match own_channel(ticket) {
        Some(channel_id) => ticket_channel::read(channel_id).await,
        None => None,
    };
    let Some(channel) = channel.filter(Found::takes_messages) else {
        return refused("tkr_err_no_channel");
    };

    let hours = hours.filter(|hours| *hours > 0);
    let hours = hours.map(|hours| Ord::min(hours, MOST_HOURS));
    let reason = reason.map(|reason| cut_text(reason.trim(), LONGEST_REASON));
    let reason = reason.filter(|reason| !reason.is_empty());

    let opener = format!("<@{}>", ticket.user_id);
    let asker = format!("<@{}>", actor.id);
    let who = [("opener", opener.as_str()), ("actor", asker.as_str())];
    let mut lines = vec![said_with(&lang, "tkr_prompt", &who)];
    lines.extend(reason.map(|reason| format!("> {reason}")));
    if let Some(hours) = hours {
        let hours = hours.to_string();
        lines.push(said_with(&lang, "tkr_prompt_auto", &[("hours", &hours)]));
    }
    let button = |style, name: &str, label: &str| {
        Button::new(style, format!("{name}{}", ticket.id), said(&lang, label))
    };
    let buttons = Component::buttons(vec![
        button(Style::Success, ACCEPT, "tkr_accept_label"),
        button(Style::Secondary, KEEP, "tkr_keep_label"),
    ]);
    let message = Message::text(lines.join("\n"))
        .with_components(vec![buttons])
        .notifying(Mentions::of_member(&ticket.user_id));
    let message_id = messages::post(&channel.id, &message).await?;

    let asked = ActiveModel {
        close_requested_at: Set(Some(now())),
        close_requested_by_id: Set(Some(actor.id.to_string())),
        close_request_reason: Set(reason.map(str::to_string)),
        close_request_auto_hours: Set(hours),
        close_request_message_id: Set(Some(message_id)),
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    };
    Entity::update_many()
        .set(asked)
        .filter(Column::Id.eq(ticket.id.as_str()))
        .filter(Column::Status.is_in([TicketStatus::Open, TicketStatus::Claimed]))
        .exec(&engine.db)
        .await?;
    Ok(())
}

/// Forgets the request the ticket was read with; `false` when somebody answered it, or
/// asked again, meanwhile.
pub async fn withdraw(db: &ADb, ticket: &Model) -> Result<bool, DbErr> {
    let Some(asked_at) = ticket.close_requested_at else {
        return Ok(false);
    };
    let mut without = ActiveModel {
        updated_at: Set(now()),
        ..<ActiveModel as Default>::default()
    };
    forget_close_request(&mut without);
    let written = Entity::update_many()
        .set(without)
        .filter(Column::Id.eq(ticket.id.as_str()))
        .filter(Column::CloseRequestedAt.eq(asked_at))
        .exec(db)
        .await?;
    Ok(written.rows_affected > 0)
}

/// Whether the delay left to answer is over.
pub fn is_overdue(ticket: &Model) -> bool {
    let hours = ticket.close_request_auto_hours.filter(|hours| *hours > 0);
    let (Some(asked_at), Some(hours)) = (ticket.close_requested_at, hours) else {
        return false;
    };
    now() >= asked_at + TimeDelta::hours(i64::from(hours))
}

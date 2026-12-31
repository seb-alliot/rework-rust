//! An old ticket: what it was about, its transcript, and what its member may still do of it,
//! with why when they may not.
use runique::{prelude::NaiveDateTime, translation::Lang};

use super::{found, heading, is_closed};
use crate::{answers::tell_text, ticket_here::TicketHere};
use base_discord::requests::messages::{
    Embed, Message,
    components::{Button, Component, Style},
};
use base_writing::sent_values::cut_text;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use entities_support::ticket::TicketStatus;
use guild_tickets::{
    cycle::{
        ending::{restoring, transcript_writing::address_of},
        opening::kept_out,
        staff_work::buttons::is_kept,
    },
    records::journal::{PRIMARY, WARNING, message_footer},
};

/// What Discord takes in a field.
const LONGEST_FIELD: usize = 1024;
const LONGEST_LABEL: usize = 200;

/// The ticket chosen in the menu of the list.
pub async fn show(call: &ComponentCall) -> Result<(), Failed> {
    let db = &call.engine.db;
    let chosen = call.values.first().map_or("", String::as_str);
    let here = match call.guild_id.as_deref() {
        Some(guild_id) => found(db, guild_id, chosen).await?,
        None => None,
    };
    let here = here.filter(|here| here.is_opener(call) && is_closed(&here.ticket));
    let Some(here) = here else {
        return tell_text(call, "y3_ticket_not_viewable").await;
    };
    let ticket = &here.ticket;
    let kept_out = kept_out(db, &ticket.guild_id, &ticket.user_id).await?;
    let is_restricted = kept_out.is_some_and(|entry| !entry.allow_reopen);
    call.update(drawn(&here, is_restricted, call.lang)).await
}

/// `is_restricted`: they are kept from opening tickets, and from opening theirs again.
fn drawn(here: &TicketHere, is_restricted: bool, lang: Lang) -> Message {
    let TicketHere {
        ticket, settings, ..
    } = here;
    let refusal = restoring::refusal(ticket, settings, &lang);
    let is_kept = is_kept(ticket);

    let mut notices = Vec::new();
    if ticket.transcript_id.is_none() {
        notices.push(said(lang, "y3_ticket_hist_no_transcript"));
    }
    if is_kept {
        notices.push(match ticket.deletion_locked_until {
            Some(until) => {
                let until = until.and_utc().timestamp().to_string();
                said_with(lang, "y3_ticket_hist_locked_until", &[("ts", &until)])
            }
            None => said(lang, "y3_ticket_hist_locked"),
        });
    }
    if is_restricted {
        notices.push(said(lang, "y3_ticket_hist_restricted"));
    }
    if let Some(why) = &refusal {
        notices.push(format!("⏳ {why}"));
    } else if let Some(next) = restoring::next_time(ticket) {
        let next = next.and_utc().timestamp().to_string();
        let next = [("ts", next.as_str())];
        notices.push(said_with(lang, "y3_ticket_hist_next_reopen", &next));
    }

    let (badge, label) = heading(ticket, lang);
    let is_archived = ticket.status == TicketStatus::Archived;
    let embed = Embed {
        title: format!("{badge} · {}", cut_text(label, LONGEST_LABEL)),
        color: if is_archived { WARNING } else { PRIMARY },
        description: (!notices.is_empty()).then(|| notices.join("\n")),
        fields: fields(here, lang),
        footer: Some(message_footer(&ticket.id)),
        ..Embed::default()
    };

    let mut buttons = Vec::new();
    if let Some(transcript_id) = &ticket.transcript_id {
        let label = said(lang, "y3_ticket_transcript");
        buttons.push(Button::link(address_of(transcript_id), label).with_emoji("📄"));
    }
    if settings.ticket_self_reopen_enabled {
        let name = format!("ticket:hist_reopen:{}", ticket.id);
        let reopen = Button::new(Style::Success, name, said(lang, "y3_ticket_btn_reopen"));
        let is_blocked = refusal.is_some() || is_restricted;
        buttons.push(reopen.with_emoji("🔓").disabled(is_blocked));
    }
    if settings.ticket_self_delete_enabled {
        let name = format!("ticket:hist_delete:{}", ticket.id);
        let label = said(lang, "y3_ticket_btn_delete_forever");
        let delete = Button::new(Style::Danger, name, label);
        buttons.push(delete.with_emoji("🗑️").disabled(is_kept));
    }
    let label = said(lang, "y3_ticket_btn_back");
    let back = Button::new(Style::Secondary, "ticket:hist_back", label);
    buttons.push(back.with_emoji("◀️"));
    Message::embed(embed).with_components(vec![Component::buttons(buttons)])
}

fn fields(here: &TicketHere, lang: Lang) -> Vec<(String, String, bool)> {
    let ticket = &here.ticket;
    let text = |name: &str| said(lang, &format!("panel_tickets_history_{name}"));
    let or_none = |written: &str, none: &str| {
        if written.is_empty() {
            text(none)
        } else {
            cut_text(written, LONGEST_FIELD).to_string()
        }
    };
    let day = |date: NaiveDateTime| format!("<t:{}:D>", date.and_utc().timestamp());
    let used = ticket.restore_count.to_string();
    let reopenings = match restoring::most(ticket, &here.settings, &lang) {
        Some(most) => {
            let most = most.to_string();
            let values = [("used", used.as_str()), ("max", &most)];
            said_with(lang, "panel_tickets_history_reopen_quota", &values)
        }
        None => used,
    };
    let closed = ticket.closed_at.map_or_else(|| "-".to_string(), day);
    vec![
        (text("f_reason"), or_none(&ticket.reason, "none_m"), false),
        (
            text("f_description"),
            or_none(&ticket.description, "none_f"),
            false,
        ),
        (text("f_opened"), day(ticket.created_at), true),
        (text("f_closed"), closed, true),
        (text("f_reopenings"), reopenings, true),
    ]
}

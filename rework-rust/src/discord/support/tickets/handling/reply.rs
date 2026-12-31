//! A free answer of the staff in the ticket, signed, under their name or the bot's.
// Bot: ticketService.ts, `handleTicketButton`, action `reply`, and `postStaffMessage`.
use runique::prelude::tracing;

use super::{for_staff, ticket_of_button, ticket_of_form};
use crate::{answers::tell_text, ticket_here::TicketHere};
use base_discord::{requests::messages::Mentions, server_content::server};
use discord_shared::{
    checks::failures::Failed,
    language::said,
    screens::forms::{Form, TextField},
    sending::calls::{Call, ComponentCall, FormCall},
};
use entities_support::ticket::Model;
use guild_tickets::{
    cycle::staff_work::ready_texts::{Place, filled},
    handling::staff_message::{
        count_answer,
        on_discord::{Answer, as_staff},
    },
};

const CONTENT: &str = "content";
const LONGEST: u16 = 2000;

/// For a ticket that isn't there as for one they don't handle.
const NOT_THEIRS: &str = "y3_ticket_not_found_or_denied";

pub async fn ask(call: &ComponentCall) -> Result<(), Failed> {
    if for_staff(call, "y3_ticket_panel_staff_only")
        .await?
        .is_none()
    {
        return Ok(());
    }
    let form = Form::new(
        format!("modal:ticket:reply:{}", ticket_of_button(call)),
        said(call.lang, "y3_ticket_reply_modal_title"),
    )
    .with(
        said(call.lang, "y3_ticket_reply_modal_label"),
        TextField::paragraph(CONTENT).at_most(LONGEST),
    );
    call.open_form(&form).await
}

pub async fn send(call: &FormCall) -> Result<(), Failed> {
    call.answer_later_privately().await?;
    let Some(here) = TicketHere::named(call, ticket_of_form(call), NOT_THEIRS).await? else {
        return Ok(());
    };
    if !here.is_staff(call) {
        return tell_text(call, NOT_THEIRS).await;
    }
    let content = call.text(CONTENT).unwrap_or_default().trim();
    let is_sent = post_as_staff(call, &here.ticket, content, Mentions::Members).await?;
    let told = if is_sent {
        "y3_ticket_reply_sent"
    } else {
        "y3_ticket_reply_channel"
    };
    tell_text(call, told).await
}

/// Posts `text`, its `{names}` replaced, where the member acts from: in the ticket, or under
/// the request it still is. `false` when nothing can be written there.
pub(super) async fn post_as_staff(
    call: &Call,
    ticket: &Model,
    text: &str,
    notified: Mentions,
) -> Result<bool, Failed> {
    let (Some(guild_id), Some(here), Some(staff)) = (
        call.guild_id.as_deref(),
        call.place(),
        call.described_member(),
    ) else {
        return Ok(false);
    };
    let server = server::server(guild_id).await.ok();
    let server = server.as_deref().and_then(Option::as_ref);
    let place = Place {
        guild_id,
        channel_id: here.channel_id,
        server_name: server.map_or("", |server| server.name.as_str()),
    };
    let content = filled(text, ticket, &format!("<@{}>", call.user_id), &place);
    let answer = Answer {
        content: &content,
        place: &place,
        parent_id: here.parent_id.filter(|_| here.is_thread),
        profile: None,
        notified,
    };
    let sent = as_staff(&call.engine, ticket, &staff, answer).await;
    sent.map_err(|why| {
        tracing::error!(%why, "message du staff non envoyé dans le ticket");
        Failed::Undelivered("message du staff non envoyé dans le ticket")
    })?;
    count_answer(&call.engine.db, ticket, &call.user_id).await;
    Ok(true)
}

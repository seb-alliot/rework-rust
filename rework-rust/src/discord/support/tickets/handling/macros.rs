//! The macros of a ticket: the panel that shows them, and the one chosen.
// Bot: ticketService.ts, `showMacroPicker` and `sendChosenMacro`.
use runique::prelude::*;

use super::{actor, for_staff, reply::post_as_staff, staff_panel, ticket_of_button};
use crate::{answers::UNKNOWN_TO_BUTTON, ticket_here::TicketHere};
use base_discord::requests::messages::{Mentions, Message};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use entities_support::ticket_macro::Entity;
use guild_tickets::cycle::staff_work::macro_actions;

pub async fn show(call: &ComponentCall) -> Result<(), Failed> {
    let Some(here) = for_staff(call, "y3_ticket_macros_staff_only").await? else {
        return Ok(());
    };
    let panel = staff_panel::drawn(call, &here.ticket).await?;
    call.answer_privately(&panel).await
}

/// Sends the macro chosen in the panel, then does what it does besides.
pub async fn send(call: &ComponentCall) -> Result<(), Failed> {
    let here = TicketHere::named(call, ticket_of_button(call), UNKNOWN_TO_BUTTON).await?;
    let Some(here) = here else {
        return Ok(());
    };
    if !here.is_staff(call) {
        return replace_panel(call, said(call.lang, "y3_ticket_macros_staff_only")).await;
    }
    // Bot: Discord was only answered once everything was done, often past its three seconds.
    call.update_later().await?;
    let ticket = here.ticket;
    let macro_id = call.values.first().map_or("", String::as_str);
    let chosen = search!(Entity =>
        Id eq macro_id,
        GuildId eq ticket.guild_id.as_str(),
        Enabled eq true,
    )
    .first(&call.engine.db)
    .await?;
    let Some(chosen) = chosen else {
        return replace_panel(call, said(call.lang, "y3_ticket_macro_gone")).await;
    };
    if !post_as_staff(call, &ticket, &chosen.content, Mentions::AsWritten).await? {
        return replace_panel(call, said(call.lang, "y3_ticket_macro_channel")).await;
    }

    let done = macro_actions::apply(&call.engine, &chosen, ticket, &actor(call)).await;
    let done = done.unwrap_or_else(|why| {
        // The text is sent: what follows doesn't undo it.
        tracing::error!(%why, "actions de la macro non faites");
        Vec::new()
    });
    let done = done.join(", ");
    let values = [("name", chosen.name.as_str()), ("actions", &done)];
    let told = if done.is_empty() {
        "y3_ticket_macro_sent"
    } else {
        "y3_ticket_macro_sent_actions"
    };
    replace_panel(call, said_with(call.lang, told, &values)).await
}

/// Writes over the panel, without its buttons.
async fn replace_panel(call: &ComponentCall, told: String) -> Result<(), Failed> {
    let told = Message::text(told).with_components(Vec::new());
    call.update(told).await
}

//! The two buttons under the automatic answer: it was enough and the ticket closes, or the
//! staff is called. For who opened the ticket, and the staff.
// Bot: ticketAutoReplyService.ts, `handleAutoReplyButton`.
use runique::{
    prelude::{serde_json::json, tracing},
    translation::Lang,
};
use twilight_model::channel::message::{MessageFlags, component::Component};

use super::{
    articles::count_one_more,
    first_answer::{HUMAN, SOLVED, articles_key},
};
use crate::{answers, ticket_here::TicketHere};
use base_discord::requests::messages::{Mentions, Message, edit_written};
use base_redis::shared_with_bot::kept_as;
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    sending::calls::ComponentCall,
};
use entities_support::ticket_kb_article::Column;
use guild_tickets::{
    cycle::{
        Actor,
        ending::closing,
        finding::home_of,
        staff_work::roles::{TicketRoles, mentions},
    },
    records::journal::spoken,
};

/// `ticket:aisolved:<ticket>`
pub async fn solved(call: &ComponentCall) -> Result<(), Failed> {
    let Some((here, lang)) = pressed(call, SOLVED).await? else {
        return Ok(());
    };
    call.update_later().await?;
    let ticket_id = here.ticket.id.as_str();
    let used: Option<Vec<String>> = kept_as(&call.engine, &articles_key(ticket_id)).await;
    if let Some(ids) = used {
        count_one_more(&call.engine.db, Column::ResolvedCount, &ids).await;
    }
    take_buttons_away(call).await;
    call.follow_up_privately(&Message::text(said(lang, "tkai_auto_solved")))
        .await?;
    let actor = Actor {
        id: &call.user_id,
        username: &call.user.name,
    };
    closing::close(&call.engine, ticket_id, &actor).await?;
    Ok(())
}

/// `ticket:aihuman:<ticket>`
pub async fn human(call: &ComponentCall) -> Result<(), Failed> {
    let Some((here, lang)) = pressed(call, HUMAN).await? else {
        return Ok(());
    };
    call.update_later().await?;
    take_buttons_away(call).await;

    let ticket = &here.ticket;
    let (kind, kept) = (
        ticket.ticket_type_id.as_deref(),
        ticket.staff_role_id.as_deref(),
    );
    let TicketRoles { staff, ping, .. } = TicketRoles::of(&here.settings, kind, kept);
    let called = if ping.is_empty() { staff } else { ping };
    let opener = format!("<@{}>", ticket.user_id);
    let asks = said_with(lang, "tkai_auto_human", &[("user", opener.as_str())]);
    let text = format!("{} {asks}", mentions(&called).unwrap_or_default());
    let message = Message::text(text.trim()).notifying(Mentions::Only {
        users: Vec::new(),
        roles: called,
    });
    call.answer(&message).await
}

/// The ticket of the button and the language it is spoken in, `None` once told why who
/// pressed it may not.
async fn pressed(call: &ComponentCall, prefix: &str) -> Result<Option<(TicketHere, Lang)>, Failed> {
    let ticket_id = call.custom_id.strip_prefix(prefix).unwrap_or_default();
    let Some(here) = TicketHere::named(call, ticket_id, answers::UNKNOWN_TO_BUTTON).await? else {
        return Ok(None);
    };
    let lang = spoken(&call.engine, home_of(&here.ticket)).await;
    if !here.is_opener(call) && !here.is_staff(call) {
        answers::tell(call, said(lang, "tkai_auto_not_opener")).await?;
        return Ok(None);
    }
    Ok(Some((here, lang)))
}

/// The answer stays, without its buttons.
// Bot: sent no component at all, but the text of the answer is one too since it is shown in
// a container.
async fn take_buttons_away(call: &ComponentCall) {
    let Some(message) = &call.message else {
        return;
    };
    let parts = message.components.iter();
    let parts: Vec<&Component> = parts
        .filter(|part| !matches!(part, Component::ActionRow(_)))
        .collect();
    // The only flag Discord takes back with an edit: it goes with the containers.
    let flags = message.flags.unwrap_or(MessageFlags::empty()) & MessageFlags::IS_COMPONENTS_V2;
    let edited = json!({ "components": parts, "flags": flags.bits() });
    let (channel_id, message_id) = (message.channel_id.to_string(), message.id.to_string());
    if let Err(refusal) = edit_written(&channel_id, &message_id, edited).await {
        let why = refusal.in_full();
        tracing::warn!(
            why,
            channel_id,
            message_id,
            "boutons de la réponse automatique restés"
        );
    }
}

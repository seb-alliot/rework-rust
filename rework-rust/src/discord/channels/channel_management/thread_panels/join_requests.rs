//! « Demander à rejoindre » : a member asks for a private thread, its owner answers.
use runique::prelude::tracing;

use super::{ANSWER, Here, JOIN, actions, actions::Action, either, two_after};
use base_discord::{
    Refusal,
    requests::messages::{
        self, Mentions, Message,
        components::{Button, Component, Style},
    },
};
use discord_shared::{
    checks::failures::Failed,
    sending::calls::{Call, ComponentCall},
};
use guild_channels::threads::{
    thread_panels::{join_requests, on_discord, opened},
    thread_rows::wait_for_turn,
};

/// The button is in the channel of the thread, not in the thread.
pub async fn ask(call: &ComponentCall) -> Result<(), Failed> {
    let thread_id = call.custom_id.strip_prefix(JOIN);
    let (Some(guild_id), Some(thread_id)) = (call.guild_id.as_deref(), thread_id) else {
        return Ok(());
    };
    call.answer_later_privately().await?;
    let told = request(call, guild_id, thread_id).await?;
    call.edit_answer(&Message::text(told)).await
}

/// Passes the request on; gives what the member is told.
async fn request(call: &Call, guild_id: &str, thread_id: &str) -> Result<String, Failed> {
    let engine = &call.engine;
    let lang = call.lang;
    let member_id = &call.user_id;
    let closed = || either(lang, "❌ Ce fil est fermé.", "❌ This thread is closed.");

    let Some(record) = opened::find(&engine.db, thread_id).await? else {
        return Ok(closed());
    };
    let thread = on_discord::read(thread_id).await.map_err(Refusal::from)?;
    let Some(thread) = thread else {
        return Ok(closed());
    };
    if record.closed_at.is_some() {
        if thread.is_archived() {
            return Ok(closed());
        }
        // A message brought it back since.
        opened::note_closed(&engine.db, &[thread_id], false).await?;
    }
    let mut banned = record.banned_ids.iter().flatten();
    if banned.any(|id| id == member_id) {
        return Ok(either(
            lang,
            "❌ Tu ne peux pas rejoindre ce fil.",
            "❌ You can’t join this thread.",
        ));
    }
    let is_in = on_discord::has_member(thread_id, member_id).await;
    if is_in.map_err(Refusal::from)? {
        return Ok(either(
            lang,
            format!("Tu es déjà dans ce fil : <#{thread_id}>"),
            format!("You’re already in this thread: <#{thread_id}>"),
        ));
    }

    // Pressed twice at once, the button asks once.
    let _turn = wait_for_turn(guild_id, &format!("join:{thread_id}:{member_id}")).await;
    if let Some(message_id) = join_requests::waiting(engine, thread_id, member_id).await {
        let is_there = messages::is_there(thread_id, &message_id).await;
        if is_there.map_err(Refusal::from)? {
            return Ok(either(
                lang,
                "Ta demande attend déjà une réponse.",
                "Your request is already waiting for an answer.",
            ));
        }
    }
    let owner_id = &record.owner_id;
    let message_id = match messages::post(thread_id, &asking(call, owner_id)).await {
        Ok(message_id) => message_id,
        Err(error) => {
            tracing::warn!(%error, thread_id, "demande d'accès non transmise");
            return Ok(either(
                lang,
                "❌ Impossible de transmettre ta demande.",
                "❌ Couldn’t pass on your request.",
            ));
        }
    };
    join_requests::remember(engine, thread_id, member_id, &message_id).await;
    Ok(either(
        lang,
        format!("✅ Demande envoyée à <@{owner_id}>."),
        format!("✅ Request sent to <@{owner_id}>."),
    ))
}

/// Who asks isn't mentioned: in a private thread, that would let them in.
fn asking(call: &Call, owner_id: &str) -> Message {
    let lang = call.lang;
    let who = format!("**{}** ({})", call.shown_name(), call.user_tag());
    let answer = |style: Style, name: &str, label: String| {
        let custom_id = format!("{ANSWER}{name}:{}", call.user_id);
        Button::new(style, custom_id, label)
    };
    let buttons = vec![
        answer(Style::Success, "ok", either(lang, "Accepter", "Accept")),
        answer(Style::Secondary, "no", either(lang, "Refuser", "Decline")),
        answer(Style::Danger, "ban", either(lang, "Bannir", "Ban")),
    ];
    Message::text(either(
        lang,
        format!("<@{owner_id}> : {who} demande à rejoindre le fil."),
        format!("<@{owner_id}>: {who} asks to join the thread."),
    ))
    .with_components(vec![Component::buttons(buttons)])
    .notifying(Mentions::of_member(owner_id))
}

pub async fn answer(call: &ComponentCall) -> Result<(), Failed> {
    let Some((decision, member_id)) = two_after(ANSWER, &call.custom_id) else {
        return Ok(());
    };
    let Some(here) = Here::or_tell(call, false).await? else {
        return Ok(());
    };
    let lang = call.lang;
    if !here.allows(Action::Add) {
        let refused = either(
            lang,
            "❌ Seuls le propriétaire et ses membres de confiance répondent aux demandes.",
            "❌ Only the owner and their trusted members answer requests.",
        );
        return call.answer_privately(&Message::text(refused)).await;
    }
    call.update_later().await?;
    let by = format!("<@{}>", call.user_id);
    let member = [member_id.to_string()];
    let told = match decision {
        "ok" => {
            let outcome = actions::run(&here, Action::Add, &member).await?;
            if outcome.is_done && !here.is_banned(member_id) {
                either(
                    lang,
                    format!("✅ <@{member_id}> a rejoint le fil (accepté par {by})."),
                    format!("✅ <@{member_id}> joined the thread (accepted by {by})."),
                )
            } else {
                format!("❌ {}", outcome.told)
            }
        }
        "ban" => {
            let outcome = actions::run(&here, Action::Ban, &member).await?;
            if outcome.is_done {
                either(
                    lang,
                    format!("🚫 Demande refusée et membre banni du fil par {by}."),
                    format!("🚫 Request declined and member banned by {by}."),
                )
            } else {
                format!("❌ {}", outcome.told)
            }
        }
        _ => either(
            lang,
            format!("Demande refusée par {by}."),
            format!("Request declined by {by}."),
        ),
    };
    // Kept until then: the member would ask again beside a request still shown.
    join_requests::forget(&call.engine, here.thread_id, member_id).await;
    call.edit_answer(&Message::text(told).with_components(Vec::new()))
        .await
}

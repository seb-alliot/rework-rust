//! `/rep give`: thanks a member, for the whole channel to see.
use base_discord::{
    requests::messages::{Mentions, components::Component},
    server_content::emojis::Emojis,
};
use discord_shared::{
    checks::failures::Failed,
    language::{said, said_with},
    screens::panels::{self, Panel, SUCCESS},
    sending::calls::CommandCall,
};
use guild_reputation::thanks::{self, Outcome, Thanks};

use super::refusals;

pub async fn give(call: &CommandCall, guild_id: &str) -> Result<(), Failed> {
    let Some(target) = call.member("membre") else {
        return Ok(());
    };
    let lang = call.lang;
    let reason = call.text("raison");
    let receiver_id = target.user.id.to_string();
    let receiver = format!("<@{receiver_id}>");
    let thanks = Thanks {
        giver_id: call.user_id.clone(),
        receiver_id,
        is_for_a_bot: target.user.bot,
        reason: reason.map(str::to_string),
        channel_id: call.channel_ids.first().cloned(),
        message_id: None,
        reaction_emoji: None,
    };
    let outcome = thanks::give(&call.engine, guild_id, thanks).await?;
    let emojis = Emojis::of_discord().await;
    let total = match outcome {
        Outcome::Given(total) => total.to_string(),
        Outcome::Refused(refusal) => {
            let title = said(lang, "b2_rep_impossible");
            let why = refusals::told(lang, refusal);
            let message = panels::refusal(&emojis, &title, &why);
            return call.answer_privately(&message).await;
        }
    };

    let giver = format!("<@{}>", call.user_id);
    let values = [("from", giver.as_str()), ("to", receiver.as_str())];
    let mut body = said_with(lang, "b2_rep_give_field", &values);
    if let Some(reason) = reason {
        body.push_str(&format!("\n{} *{reason}*", emojis.draw(":dot:")));
    }
    let values = [("user", receiver.as_str()), ("total", total.as_str())];
    let panel = Panel {
        color: SUCCESS,
        title: format!(
            "{} {}",
            emojis.draw(":star:"),
            said(lang, "b2_rep_give_title")
        ),
        picture: None,
        parts: vec![Component::text(body)],
        footer: said_with(lang, "b2_rep_give_footer", &values),
    };
    // Who is thanked is notified. The reason is free: a role or everyone named in it isn't.
    let message = panel.drawn(&emojis).notifying(Mentions::Members);
    call.answer(&message).await
}

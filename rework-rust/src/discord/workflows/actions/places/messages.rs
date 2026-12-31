//! The messages an automation sends. Their text mixes what the staff wrote with what the
//! members did: it notifies nobody, except above an embed, which is there to do it.
use runique::prelude::{serde_json::json, tracing};

use super::{
    LONGEST_MESSAGE, buttons, content_in,
    embeds::{embed_of, menu},
    reason, setting, text_in,
};
use crate::{
    actions::checks::log_channel,
    effects::{Around, Refused},
    reading::{
        found::{given, given_message, given_place},
        spoken,
    },
};
use base_discord::{
    requests::messages::{self, Embed, Message, Reply},
    server_content::server,
};
use base_writing::sent_values::cut_text;
use discord_shared::language::said_with;
use guild_workflows::{effects::ActionCall, values::MemberValue};

const LOG_COLOR: u32 = 0x5865f2;
const LONGEST_LOG: usize = 4096;

pub(super) async fn send(around: &Around<'_>, call: ActionCall<'_>) -> Result<(), Refused> {
    let place = given_place(around, given(call.inputs, "channel")).await?;
    let row = buttons::row(around.workflow_id, call.node_id, setting(call, "buttons"));
    let message = Message {
        content: Some(content_in(call, "Envoyer un message")?),
        components: row.map(|row| vec![row]),
        ..Message::default()
    };
    messages::post_or_why(&place.id, &message).await?;
    Ok(())
}

pub(super) async fn send_embed(around: &Around<'_>, call: ActionCall<'_>) -> Result<(), Refused> {
    let place = given_place(around, given(call.inputs, "channel")).await?;
    let Some(embed) = embed_of(call) else {
        return Err(Refused::of(
            "Envoyer un embed",
            "titre et description vides",
        ));
    };
    let above = text_in(call, "content");
    let above = cut_text(above.trim(), LONGEST_MESSAGE);
    // The members and the roles it names, never everyone.
    let notified: &[&str] = if above.is_empty() {
        &[]
    } else {
        &["users", "roles"]
    };
    let rows = [
        menu(around.workflow_id, call.node_id, setting(call, "infoMenu")),
        buttons::row(around.workflow_id, call.node_id, setting(call, "buttons")),
    ];
    let rows: Vec<_> = rows.into_iter().flatten().collect();
    let message = json!({
        "content": above,
        "embeds": [embed.written()],
        "components": rows,
        "allowed_mentions": { "parse": notified },
    });
    messages::post_written(&place.id, message).await?;
    Ok(())
}

/// Writes to the member. One who left, or who takes no private message, is no failure.
pub(super) async fn tell_member(around: &Around<'_>, call: ActionCall<'_>) -> Result<(), Refused> {
    let Some(target) = MemberValue::read(given(call.inputs, "member")) else {
        return Err(Refused::of("Membre", "entrée absente ou invalide"));
    };
    let member = server::member(around.here, &target.id).await.ok();
    if member.is_none_or(|member| member.is_none()) {
        tracing::debug!(user = target.id, "message privé impossible : membre parti");
        return Ok(());
    }
    // A text alone, an embed alone, or both.
    let embed = embed_of(call);
    let text = text_in(call, "text");
    let text = cut_text(text.trim(), LONGEST_MESSAGE);
    if embed.is_none() && text.is_empty() {
        return Err(Refused::of("Envoyer un message privé", "le texte est vide"));
    }
    let message = Message {
        content: (!text.is_empty()).then(|| text.to_string()),
        embeds: embed.into_iter().collect(),
        ..Message::default()
    };
    let name = [("server", around.server.name.as_str())];
    let sent_from = said_with(spoken(around).await, "y3_patch_sent_from", &name);
    if let Err(refusal) = messages::tell(&target.id, message, &sent_from).await {
        tracing::debug!(%refusal, user = target.id, "message privé impossible");
    }
    Ok(())
}

/// Answers the message, or posts alone once it is gone: an automation may have removed it.
pub(super) async fn answer(around: &Around<'_>, call: ActionCall<'_>) -> Result<(), Refused> {
    const ACTION: &str = "Répondre à un message";

    let answered = given(call.inputs, "message");
    let (place, answered) = given_message(around, answered, ACTION).await?;
    let message = Message {
        reply_to: Some(Reply {
            message_id: answered.id,
            must_exist: false,
        }),
        ..Message::text(content_in(call, ACTION)?)
    };
    messages::post_or_why(&place.id, &message).await?;
    Ok(())
}

pub(super) async fn write_in_logs(
    around: &Around<'_>,
    call: ActionCall<'_>,
) -> Result<(), Refused> {
    const ACTION: &str = "Écrire dans les logs";

    let text = text_in(call, "text");
    let text = cut_text(text.trim(), LONGEST_LOG);
    if text.is_empty() {
        return Err(Refused::of(ACTION, "le texte est vide"));
    }
    let place = log_channel(around, ACTION).await?;
    let embed = Embed {
        color: LOG_COLOR,
        description: Some(text.to_string()),
        footer: Some(reason(around).await),
        ..Embed::default()
    };
    messages::post_or_why(&place.id, &Message::embed(embed)).await?;
    Ok(())
}

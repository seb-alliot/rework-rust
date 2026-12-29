//! Says again, under the name and the picture of each author, what a transcript kept.
// Bot: ticketLifecycleService.ts, `replayTranscript`.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::Lang,
};

use super::{super::Actor, kept_messages::KeptMessage, own};
use crate::{
    cycle::{NotDone, embed},
    records::journal,
};
use base_discord::requests::{
    messages::{self, Message},
    webhooks::{self, Appearance, WebhookKey},
};
use base_writing::sent_values::cut_text;

const WEBHOOK_NAME: &str = "Kotbo Restore";
const LONGEST_MESSAGE: usize = 2000;
const LONGEST_NAME: usize = 80;

/// Discord refuses it in the name of a webhook.
static REFUSED_NAME: LazyLock<Regex> = LazyLock::new(|| Regex::new("(?i)clyde").unwrap());

/// Sends the messages again in the channel. One Discord refuses is left out.
pub(super) async fn replay(
    channel_id: &str,
    kept: &[KeptMessage],
    actor: &Actor<'_>,
    lang: &Lang,
) -> Result<(), NotDone> {
    if kept.is_empty() {
        return Ok(());
    }
    let by = [("actor", actor.username), ("actorId", actor.id)];
    let heading = embed(
        own(lang, "history_title", &[]),
        own(lang, "history_desc", &by),
        journal::PRIMARY,
    );
    messages::post(channel_id, &Message::embed(heading)).await?;

    let webhook = webhooks::create(channel_id, WEBHOOK_NAME, "").await?;
    let missing = || NotDone::Failed("webhook de restauration sans clé".to_string());
    let key = webhook.key().ok_or_else(missing)?;
    for message in kept {
        say_again(&key, message, lang).await;
    }
    let reason = own(lang, "audit_restore_done", &[]);
    if let Err(error) = webhooks::remove(&key, &reason).await {
        tracing::warn!(%error, "webhook de restauration non retiré");
    }
    Ok(())
}

async fn say_again(key: &WebhookKey, message: &KeptMessage, lang: &Lang) {
    let has_nothing = message.content.is_empty() && message.embeds.is_empty();
    if has_nothing && message.name.is_empty() {
        return;
    }
    let name = match cut_text(&message.name, LONGEST_NAME) {
        "" => own(lang, "history_user", &[]),
        name => REFUSED_NAME.replace_all(name, "C|yde").into_owned(),
    };
    let name = own(lang, "history_username", &[("name", &name)]);

    let mut written = json!({ "allowed_mentions": { "parse": [] } });
    if has_nothing {
        written["content"] = Value::from(own(lang, "history_empty_message", &[]));
    } else if !message.content.is_empty() {
        written["content"] = Value::from(cut_text(&message.content, LONGEST_MESSAGE));
    }
    if !message.embeds.is_empty() {
        written["embeds"] = json!(message.embeds);
    }
    let shown = Appearance {
        name: Some(&name),
        avatar_url: message.avatar_url.as_deref(),
        keeps_embeds: true,
        ..Appearance::default()
    };
    if let Err(refusal) = webhooks::send_written(key, written, shown).await {
        tracing::warn!(why = refusal.in_full(), "message non rejoué dans un ticket");
    }
}

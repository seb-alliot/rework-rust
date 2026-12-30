//! What becomes of a message no configuration accepts: its author is told, and it may be
//! removed after a while. A restart meanwhile leaves both where they are.
use std::sync::{Mutex, PoisonError};

use runique::{
    prelude::{
        serde_json::{self, json},
        *,
    },
    tokio::sync::Mutex as Awaited,
    translation::Lang,
};
use twilight_model::gateway::payload::incoming::MessageCreate;

use super::Received;
use base_discord::{
    requests::messages,
    rights::permissions::{MANAGE_MESSAGES, SEND_MESSAGES},
    server_content::server::Member,
};
use base_writing::sent_values::cut_text;
use guild_channels::threads::auto_threads::applied::{AutoThread, Configuration};
use guild_core::language;

const LONGEST_MESSAGE: usize = 2000;

/// The identifier of a warning, held until Discord gives it.
type Warning = Arc<Awaited<Option<String>>>;

/// The warnings still shown, by the message they answer.
static WARNINGS: LazyLock<Mutex<HashMap<String, Warning>>> = LazyLock::new(Mutex::default);

/// Whether this message of the bot is a warning, which opens no thread. Discord may
/// announce it before it answers who posted it: this waits for the answer.
pub async fn is_warning(message: &MessageCreate, message_id: &str) -> bool {
    let reference = message.reference.as_ref();
    let Some(answered) = reference.and_then(|reference| reference.message_id) else {
        return false;
    };
    let warning = {
        let warnings = WARNINGS.lock().unwrap_or_else(PoisonError::into_inner);
        warnings.get(&answered.to_string()).cloned()
    };
    match warning {
        Some(warning) => warning.lock().await.as_deref() == Some(message_id),
        None => false,
    }
}

pub async fn apply(received: &Received<'_>, config: &AutoThread) {
    let (channel_id, message_id) = (received.channel_id, &received.message_id);
    let is_allowed =
        |member: &Member, needed: u128| received.server.allows(channel_id, member, needed);
    // Who moderates may write an instruction there.
    if author_of(received.message).is_some_and(|author| is_allowed(&author, MANAGE_MESSAGES)) {
        return;
    }
    let chosen = config.chosen();
    let is_removed = chosen.reject_action == "delete";
    if is_removed && !is_allowed(received.bot, MANAGE_MESSAGES) {
        return;
    }
    let warning_id = if is_allowed(received.bot, SEND_MESSAGES) {
        warn(received, chosen).await
    } else {
        None
    };
    if !is_removed && warning_id.is_none() {
        return;
    }

    let delay = u64::try_from(chosen.reject_delay_seconds).unwrap_or_default();
    let (channel_id, message_id) = (channel_id.to_string(), message_id.clone());
    tokio::spawn(async move {
        tokio::time::sleep(Duration::from_secs(delay)).await;
        if is_removed {
            remove(&channel_id, &message_id).await;
        }
        if let Some(warning_id) = warning_id {
            remove(&channel_id, &warning_id).await;
            forget(&message_id);
        }
    });
}

/// Answers the message; gives the identifier of the answer.
async fn warn(received: &Received<'_>, chosen: &Configuration) -> Option<String> {
    let Received {
        engine,
        guild_id,
        channel_id,
        message_id,
        message,
        ..
    } = received;
    let lang = language::spoken_on(&engine.db, guild_id).await;
    let author_id = message.author.id.to_string();
    let content = chosen
        .reject_message
        .as_deref()
        .unwrap_or_else(|| usual_text(lang, chosen.reject_action == "delete"))
        .replace("{user}", &format!("<@{author_id}>"))
        .replace("{channel}", &format!("<#{channel_id}>"))
        .replace("{delay}", &chosen.reject_delay_seconds.to_string());
    let answer = json!({
        "content": cut_text(&content, LONGEST_MESSAGE),
        "allowed_mentions": { "parse": [], "users": [author_id], "replied_user": true },
        "message_reference": { "message_id": message_id, "fail_if_not_exists": true },
    });

    let warning = Warning::default();
    let mut held = warning.lock().await;
    {
        let mut warnings = WARNINGS.lock().unwrap_or_else(PoisonError::into_inner);
        warnings.insert(message_id.clone(), warning.clone());
    }
    match messages::post_written(channel_id, answer).await {
        Ok(warning_id) => {
            *held = Some(warning_id.clone());
            Some(warning_id)
        }
        Err(refusal) => {
            tracing::warn!(%refusal, guild_id, channel_id, "avertissement de fil automatique non envoyé");
            forget(message_id);
            None
        }
    }
}

fn forget(message_id: &str) {
    let mut warnings = WARNINGS.lock().unwrap_or_else(PoisonError::into_inner);
    warnings.remove(message_id);
}

async fn remove(channel_id: &str, message_id: &str) {
    if let Err(error) = messages::remove(channel_id, message_id, "").await {
        tracing::warn!(%error, channel_id, message_id, "message hors sujet ou avertissement non supprimé");
    }
}

/// What the bot says when the staff wrote nothing.
fn usual_text(lang: Lang, is_removed: bool) -> &'static str {
    match (lang, is_removed) {
        (Lang::Fr, true) => {
            "{user}, ton message ne correspond pas à ce qu’attend ce salon : il sera retiré dans {delay} s."
        }
        (Lang::Fr, false) => "{user}, ton message ne correspond pas à ce qu’attend ce salon.",
        (_, true) => {
            "{user}, your message doesn’t match what this channel expects: it will be removed in {delay}s."
        }
        (_, false) => "{user}, your message doesn’t match what this channel expects.",
    }
}

/// The author with the roles the event gives, for their rights in the channel.
fn author_of(message: &MessageCreate) -> Option<Member> {
    let member = message.member.as_ref()?;
    let author = &message.author;
    serde_json::from_value(json!({
        "nick": member.nick,
        "roles": member.roles,
        "user": { "id": author.id, "username": author.name },
    }))
    .ok()
}

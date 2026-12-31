//! What the staff is told of the captcha, in the channel chosen for it.
use std::sync::{Mutex, PoisonError};

use runique::prelude::*;

use super::{Captcha, chosen};
use base_discord::requests::messages::{Mentions, Message};
use guild_discord_logs::event_channel;
use guild_moderation::bot_texts::said;

pub async fn log(captcha: &Captcha<'_>, key: &str, values: &[(&str, &str)]) {
    write(captcha, said(captcha.lang, key, values)).await;
}

async fn write(captcha: &Captcha<'_>, line: String) {
    let of_module = chosen(captcha.settings.captcha_log_channel_id.as_ref());
    let message = Message::text(line).notifying(Mentions::Members);
    event_channel::publish(
        captcha.db(),
        captcha.guild_id(),
        "security_captcha",
        of_module,
        message,
    )
    .await;
}

/// Tells why the captcha can't work. Once in a row for the same reason: a wave of arrivals
/// must not flood the journal.
pub async fn report(captcha: &Captcha<'_>, problem: String) {
    static REPORTED: LazyLock<Mutex<HashMap<String, String>>> = LazyLock::new(Mutex::default);

    let guild_id = captcha.guild_id();
    let line = format!("⚠️ {problem}");
    {
        let mut reported = REPORTED.lock().unwrap_or_else(PoisonError::into_inner);
        let last = reported.insert(guild_id.to_string(), problem.clone());
        if last.as_ref() == Some(&problem) {
            return;
        }
    }
    tracing::warn!(guild_id, problem, "captcha à revoir");
    write(captcha, line).await;
}

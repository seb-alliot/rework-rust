//! What the channel is told of a sanction, when the server wants it: its own words, or those
//! of the bot.
// Bot: spam/publicMessage.ts.
use runique::{prelude::tracing, translation::Lang};

use super::Caught;
use base_discord::requests::messages::{Mentions, Message, post};
use base_writing::sent_values::cut_text;
use guild_moderation::bot_texts::{filled, said};
use guild_raid_protection::spam::judgement::Action;

/// Discord refuses a longer message.
const LONGEST: usize = 2000;

pub(super) async fn post_about(caught: &Caught<'_>) {
    let (settings, posted, lang) = (caught.settings, caught.posted, caught.lang);
    if !settings.public_message_enabled {
        return;
    }
    let lasts = duration(settings.timeout_minutes, lang);
    let (sanction, lasts) = match caught.action {
        Action::Ban => (said(lang, "spam_pub_sanction_ban", &[]), "-"),
        Action::TimeOut => {
            let values = [("duree", lasts.as_str())];
            let sanction = said(lang, "spam_pub_sanction_timeout", &values);
            (sanction, lasts.as_str())
        }
        Action::Log | Action::Delete => (said(lang, "spam_pub_sanction_delete", &[]), "-"),
    };
    let chosen = settings.public_message.as_deref();
    let text = match chosen.filter(|text| !text.trim().is_empty()) {
        Some(text) => text.to_string(),
        None => said(lang, "spam_pub_default", &[]),
    };
    let user_id = posted.author.id();
    let values = [
        ("user", format!("<@{user_id}>")),
        ("sanction", sanction),
        ("raison", caught.main_reasons()),
        ("duree", lasts.to_string()),
    ];
    let values = values
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    let text = filled(&text, &values);
    let message = Message::text(cut_text(&text, LONGEST)).notifying(Mentions::of_member(user_id));
    if let Err(error) = post(posted.channel_id, &message).await {
        let channel_id = posted.channel_id;
        tracing::debug!(%error, channel_id, "sanction de l'anti-spam non annoncée");
    }
}

/// `1 h 30 min` for 90, `45 min` for 45.
fn duration(minutes: i32, lang: Lang) -> String {
    let minutes = Ord::max(minutes, 1);
    let (hours, minutes) = (minutes / 60, minutes % 60);
    let mut parts = Vec::new();
    if hours > 0 {
        let count = hours.to_string();
        parts.push(said(lang, "spam_pub_duration_hours", &[("count", &count)]));
    }
    if minutes > 0 || hours == 0 {
        let count = minutes.to_string();
        parts.push(said(
            lang,
            "spam_pub_duration_minutes",
            &[("count", &count)],
        ));
    }
    parts.join(" ")
}

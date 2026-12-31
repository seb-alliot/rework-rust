//! What the staff is told of a scam, in the channel chosen for it.
use runique::{prelude::tracing, translation::Lang};

use base_database::db::now;
use base_discord::{
    DiscordError,
    requests::messages::{Embed, Message, post},
    server_content::channels,
};
use base_writing::{
    format::iso_date,
    sent_values::{cut_text, length},
};
use discord_automod::message_filters::posted::Posted;
use discord_shared::screens::panels::DANGER;
use entities_protection::raid_protection_config::Model as Settings;
use guild_moderation::bot_texts::said;

const LONGEST_TEXT: usize = 1000;

/// A channel out of reach is only logged.
pub(super) async fn send(posted: &Posted<'_>, settings: &Settings, text: &str, lang: Lang) {
    let chosen = settings.scam_filter_alert_channel_id.as_deref();
    let Some(channel_id) = chosen.filter(|id| !id.is_empty()) else {
        return;
    };
    let named = |name: &str| said(lang, &format!("x8_scam_{name}"), &[]);
    let user_id = posted.author.id();
    let member = format!("<@{user_id}> (`{user_id}`)");
    let channel = format!("<#{}>", posted.channel_id);
    let action = settings.scam_filter_action.clone();
    let quoted = if text.is_empty() {
        named("image_placeholder")
    } else {
        shortened(text)
    };
    let embed = Embed {
        title: named("alert_title"),
        color: DANGER,
        fields: vec![
            (named("field_member"), member, true),
            (named("field_channel"), channel, true),
            (named("field_action"), action, true),
            (named("field_message"), quoted, false),
        ],
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    let sent = async {
        if let Some(channel) = channels::to_write_in(posted.guild_id, channel_id).await? {
            post(&channel.id, &Message::embed(embed)).await?;
        }
        Ok::<_, DiscordError>(())
    };
    if let Err(error) = sent.await {
        tracing::warn!(%error, channel_id, "alerte d'arnaque non postée");
    }
}

fn shortened(text: &str) -> String {
    if length(text) <= LONGEST_TEXT {
        return text.to_string();
    }
    format!("{}...", cut_text(text, LONGEST_TEXT - 3))
}

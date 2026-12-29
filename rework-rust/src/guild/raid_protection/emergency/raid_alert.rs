//! The staff told in their channel that the raid mode is on.
// Bot: raidProtectionService.ts, `sendRaidAlert`.
use runique::{prelude::*, utils::aliases::ADb};

use base_database::db::now;
use base_discord::{
    requests::messages::{
        Embed, Message,
        components::{Button, Component, Style},
        post,
    },
    server_content::channels,
};
use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_protection::raid_protection_config::Model;
use guild_core::language;
use guild_moderation::bot_texts::said;

const RED: u32 = 0xed_42_45;

/// Turned on by hand by `user_id`. A channel out of reach is only logged.
pub(super) async fn post_alert(db: &ADb, settings: &Model, user_id: &str) {
    let channel_id = settings.anti_raid_alert_channel_id.as_deref();
    let Some(channel_id) = channel_id.filter(|id| !id.is_empty()) else {
        return;
    };
    let posted = async {
        if let Some(channel) = channels::to_write_in(&settings.guild_id, channel_id).await? {
            post(&channel.id, &alert(db, settings, user_id).await).await?;
        }
        Ok::<_, Failure>(())
    };
    if let Err(error) = posted.await {
        tracing::warn!(?error, channel_id, "alerte de raid non postée");
    }
}

async fn alert(db: &ADb, settings: &Model, user_id: &str) -> Message {
    let lang = language::spoken_on(db, &settings.guild_id).await;
    let text = |key: &str| said(lang, &format!("y2_rp_{key}"), &[]);
    let applied = match settings.anti_raid_action.as_str() {
        "LOCK" => text("action_lock"),
        "CAPTCHA" => text("action_captcha"),
        "KICK" => text("action_kick"),
        other => other.to_string(),
    };
    let embed = Embed {
        title: text("title"),
        color: RED,
        description: Some(said(lang, "y2_rp_manual_by", &[("userId", user_id)])),
        fields: vec![
            (text("applied"), applied, false),
            (text("disable_field"), text("disable_manual"), false),
        ],
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    // The bot answers it.
    let turns_off = Button::new(
        Style::Danger,
        format!("rprot:raidmode_off:{}", settings.guild_id),
        text("button_off"),
    );
    let buttons = Component::buttons(vec![turns_off.with_emoji("🛑")]);
    Message::embed(embed).with_components(vec![buttons])
}

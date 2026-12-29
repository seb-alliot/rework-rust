//! The message that tells of a member who changed tier.
use runique::{prelude::*, utils::aliases::ADb};

use super::member_points::Moved;
use base_discord::{
    requests::messages::{self, Mentions, Message},
    server_content::channels,
};
use base_writing::format::grouped_number;
use entities_progression::ranked_config;
use guild_core::language;

pub(super) async fn send(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    moved: &Moved,
    settings: &ranked_config::Model,
) {
    let is_promoted = moved.tier_shift > 0;
    let (is_told, written, usual) = if is_promoted {
        (
            settings.announce_promotions,
            &settings.announce_promotion_message,
            "bot.ranked_announce_promotion",
        )
    } else {
        (
            settings.announce_demotions,
            &settings.announce_demotion_message,
            "bot.ranked_announce_demotion",
        )
    };
    let Some(channel_id) = settings.announce_channel_id.as_deref().filter(|_| is_told) else {
        return;
    };
    match channels::to_write_in(guild_id, channel_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%error, guild_id, channel_id, "salon du prestige illisible");
            return;
        }
    }

    let written = written.as_deref().map_or("", str::trim);
    let template = if written.is_empty() {
        let lang = language::spoken_on(db, guild_id).await;
        lang.get(usual).into_owned()
    } else {
        written.to_string()
    };
    let text = template
        .replace("{rp}", &grouped_number(i64::from(moved.rp_after), "fr"))
        .replace("{from}", &moved.tier_before.name)
        .replace("{tier}", &moved.tier_after.name)
        .replace("{user}", &format!("<@{user_id}>"));
    let message = Message::text(text).notifying(Mentions::Only {
        users: vec![user_id.to_string()],
        roles: Vec::new(),
    });
    if let Err(error) = messages::post(channel_id, &message).await {
        tracing::warn!(%error, guild_id, channel_id, "changement de palier non annoncé");
    }
}

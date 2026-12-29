//! The message that tells a member they climbed.
use runique::prelude::*;
use runique::utils::aliases::ADb;

use super::{LevelSettings, climbing::Climb};
use base_discord::{
    requests::messages::{self, Mentions, Message},
    server_content::{channels, server::Member},
};
use base_settings::SETTINGS;
use guild_core::language;
use member_notifications::{
    kinds::{LEVEL_UP, Severity},
    sending::{self, Notice, Ways},
};

/// What a server writes to have its members told privately.
const PRIVATE: &str = "DM";
/// The channel the member gained their XP in.
const SAME_CHANNEL: &str = "current";

pub(super) async fn send(
    db: &ADb,
    guild_id: &str,
    member: &Member,
    climb: &Climb<'_>,
    settings: &LevelSettings,
) {
    let user_id = member.id();
    let lang = language::spoken_on(db, guild_id).await;
    let level = climb.to.to_string();
    let written = settings.message.trim();
    // Without a text of its own, the server gets the usual one in its language.
    let usual = lang.get("bot.leveling_levelup_default_message");
    let template = if written.is_empty() { &usual } else { written };
    let mut text = with_own_page(template, guild_id, user_id)
        .replace("{user}", &format!("<@{user_id}>"))
        .replace("{username}", &member.user.username)
        .replace("{level}", &level)
        .replace(
            "{leaderboard}",
            &format!(
                "{}/{guild_id}/leveling/classement/{user_id}",
                SETTINGS.dashboard_url
            ),
        );
    if let Some(coins) = &climb.coins {
        let paid = lang
            .get("bot.leveling_coin_reward")
            .replace("{amount}", &coins.amount.to_string())
            .replace("{emoji}", &coins.emoji)
            .replace("{currency}", &coins.currency);
        text.push(' ');
        text.push_str(&paid);
    }

    let channel_id = match settings.channel_id.as_deref() {
        Some(PRIVATE) => {
            let title = lang
                .get("bot.ntf_level_up_title")
                .replace("{level}", &level);
            let notice = Notice {
                guild_id,
                user_id,
                kind: &LEVEL_UP,
                title: &title,
                message: &text,
                severity: Severity::Success,
                link: None,
                actor_id: None,
                data: None,
            };
            sending::send_or_log(db, notice, Ways::default()).await;
            return;
        }
        Some(SAME_CHANNEL) | None => climb.channel_id,
        chosen => chosen,
    };
    let Some(channel_id) = channel_id else {
        return;
    };
    match channels::to_write_in(guild_id, channel_id).await {
        Ok(Some(_)) => {}
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%error, guild_id, channel_id, "salon des niveaux illisible");
            return;
        }
    }
    let message = Message::text(text).notifying(Mentions::AsWritten);
    if let Err(error) = messages::post(channel_id, &message).await {
        tracing::warn!(%error, guild_id, channel_id, "montée de niveau non annoncée");
    }
}

/// `text` where each address of the server's leaderboard leads to the member's
/// own line.
fn with_own_page(text: &str, guild_id: &str, user_id: &str) -> String {
    let page = format!("/{guild_id}/leveling/classement");
    let mut written = String::with_capacity(text.len());
    let mut rest = text;
    while let Some(at) = rest.find(&page) {
        let end = at + page.len();
        written.push_str(&rest[..end]);
        rest = &rest[end..];
        let after = rest.strip_prefix('/').unwrap_or(rest);
        let goes_on = |c: char| c == '/' || c == '_' || c.is_ascii_alphanumeric();
        // An address that already leads further stays as it is.
        if !after.starts_with(goes_on) {
            written.push('/');
            written.push_str(user_id);
            rest = after;
        }
    }
    written.push_str(rest);
    written
}

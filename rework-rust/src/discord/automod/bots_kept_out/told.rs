//! Telling of a bot removed: the journals, the staff, and who added it.
use runique::{aliases::ADb, translation::Lang};

use super::{BAN, EVENT};
use crate::admin_lock::notices::{field, red};
use base_discord::{requests::messages::Message, server_content::server::Server};
use guild_core::staff_server::{self, Alert};
use guild_discord_logs::event_channel::publish;
use guild_moderation::bot_texts::said;
use member_notifications::{
    kinds::{ADMIN_LOCK, Severity},
    sending::{Notice, Ways, send_or_log},
};

pub struct Removed<'a> {
    pub bot_id: &'a str,
    pub tag: &'a str,
    pub action: &'a str,
    pub added_by: Option<&'a str>,
    pub is_failed: bool,
}

pub async fn tell(db: &ADb, server: &Server, lang: Lang, removed: Removed<'_>) {
    let Removed {
        bot_id,
        tag,
        action,
        added_by,
        is_failed,
    } = removed;
    let guild_id = server.id();
    let text = |key: &str| said(lang, &format!("y2_am_{key}"), &[]);
    let (description, private) = if action == BAN {
        ("y2_am_bot_desc_banned", "y2_am_bot_dm_banned")
    } else {
        ("y2_am_bot_desc_kicked", "y2_am_bot_dm_kicked")
    };
    let description = if is_failed {
        "y2_am_bot_desc_failed"
    } else {
        description
    };
    let description = said(lang, description, &[("bot", tag)]);
    let adder = added_by.map_or_else(|| text("unknown"), |id| format!("<@{id}>"));
    let mut embed = red(text("bot_title"), Some(description));
    embed.fields = vec![
        field("Bot".to_string(), &format!("{tag} (<@{bot_id}>)"), true),
        field(text("field_added_by"), &adder, true),
        field(text("field_action"), action, true),
        field(text("field_reason"), &text("bot_why"), false),
    ];
    publish(db, guild_id, EVENT, None, Message::embed(embed.clone())).await;
    staff_server::tell(db, guild_id, Alert::Moderation, embed).await;

    let Some(user_id) = added_by.filter(|_| !is_failed) else {
        return;
    };
    let values = [("bot", tag), ("guild", server.name.as_str())];
    let notice = Notice {
        guild_id,
        user_id,
        kind: &ADMIN_LOCK,
        title: &text("bot_dm_title"),
        message: &said(lang, private, &values),
        severity: Severity::Warning,
        link: None,
        actor_id: None,
        data: None,
    };
    send_or_log(db, notice, Ways::default()).await;
}

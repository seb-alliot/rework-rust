//! A channel or a category made, changed or deleted.
use runique::{prelude::*, translation::Lang};
use twilight_model::{
    channel::ChannelType,
    guild::audit_log::AuditLogEventType::{ChannelCreate, ChannelDelete, ChannelUpdate},
};

use super::{
    CHANGED, GONE, LONGEST_VALUE, MADE, Told, card_button, states::ChannelState, text, undone,
    yes_or_no,
};
use crate::{audit_feed::who_did, changes_kept, messages::lang_of};
use discord_shared::language::said_with;
use guild_discord_logs::publishing::cut;

const KIND: &str = "channel_lifecycle";
/// For the old subject and the new one to fit together.
const LONGEST_TOPIC: usize = 350;

pub(super) async fn tell_made(db: &ADb, guild: u64, id: u64, channel: &ChannelState) {
    let lang = lang_of(db, guild).await;
    let told = Told {
        kind: KIND,
        title: title(lang, "🧱", channel, "created"),
        color: MADE,
        fields: fields(lang, id, channel, kind_line(lang, channel.kind)),
        by: who_did(guild, &[ChannelCreate], id).await,
        button: Some(card_button("channel", id, "Salon")),
    };
    told.send(db, guild, lang).await;
}

pub(super) async fn tell_gone(db: &ADb, guild: u64, id: u64, channel: &ChannelState) {
    let lang = lang_of(db, guild).await;
    let told = Told {
        kind: KIND,
        title: title(lang, "🗑️", channel, "deleted"),
        color: GONE,
        fields: fields(lang, id, channel, kind_line(lang, channel.kind)),
        by: who_did(guild, &[ChannelDelete], id).await,
        button: None,
    };
    told.send(db, guild, lang).await;
}

/// `before` is `None` for a channel never heard of.
pub(super) async fn follow(
    engine: &AEngine,
    guild: u64,
    id: u64,
    before: Option<ChannelState>,
    after: ChannelState,
) {
    let before = match before {
        Some(before) => before,
        None => match undone::channel(guild, id, &after).await {
            Some(before) => before,
            None => return,
        },
    };
    tokio::join!(
        tell_changed(&engine.db, guild, id, &before, &after),
        changes_kept::channels::keep(engine, guild, id, &before, &after),
    );
}

async fn tell_changed(db: &ADb, guild: u64, id: u64, before: &ChannelState, after: &ChannelState) {
    let is_same = before.name == after.name
        && before.topic == after.topic
        && before.nsfw == after.nsfw
        && before.slow_mode == after.slow_mode;
    if is_same {
        return;
    }
    let lang = lang_of(db, guild).await;
    let told = Told {
        kind: KIND,
        title: title(lang, "🛠️", after, "updated"),
        color: CHANGED,
        fields: fields(lang, id, after, differences(lang, before, after)),
        by: who_did(guild, &[ChannelUpdate], id).await,
        button: Some(card_button("channel", id, "Salon")),
    };
    told.send(db, guild, lang).await;
}

fn differences(lang: Lang, before: &ChannelState, after: &ChannelState) -> String {
    let mut lines = Vec::new();
    if before.name != after.name {
        let names = [
            ("before", before.name.as_str()),
            ("after", after.name.as_str()),
        ];
        lines.push(said_with(lang, "y5_advancedLogs_name_change", &names));
    }
    if before.topic != after.topic {
        let shown = |topic: &Option<String>| match topic {
            Some(topic) => cut(topic, LONGEST_TOPIC),
            None => text(lang, "none_m"),
        };
        let (old, new) = (shown(&before.topic), shown(&after.topic));
        let topics = [("before", old.as_str()), ("after", new.as_str())];
        lines.push(said_with(lang, "y5_advancedLogs_topic_change", &topics));
    }
    if before.nsfw != after.nsfw {
        let shown = |nsfw: Option<bool>| yes_or_no(lang, nsfw == Some(true));
        lines.push(format!(
            "NSFW: {} -> {}",
            shown(before.nsfw),
            shown(after.nsfw)
        ));
    }
    if before.slow_mode != after.slow_mode {
        lines.push(format!(
            "Slowmode: {}s -> {}s",
            before.slow_mode.unwrap_or(0),
            after.slow_mode.unwrap_or(0)
        ));
    }
    lines.join("\n")
}

fn is_category(channel: &ChannelState) -> bool {
    channel.kind == ChannelType::GuildCategory
}

fn title(lang: Lang, icon: &str, channel: &ChannelState, what: &str) -> String {
    let named = if is_category(channel) {
        "category"
    } else {
        "channel"
    };
    format!("{icon} {}", text(lang, &format!("{named}_{what}")))
}

fn fields(
    lang: Lang,
    id: u64,
    channel: &ChannelState,
    details: String,
) -> Vec<(String, String, bool)> {
    // The mention of a category leads nowhere.
    let named = if is_category(channel) {
        (text(lang, "category"), channel.name.clone(), false)
    } else {
        let name = format!("<#{id}> ({})", channel.name);
        (text(lang, "channel"), name, false)
    };
    let details = cut(&details, LONGEST_VALUE);
    vec![named, (text(lang, "details"), details, false)]
}

fn kind_line(lang: Lang, kind: ChannelType) -> String {
    let named = match kind {
        ChannelType::GuildText => "type_text",
        ChannelType::GuildVoice => "type_voice",
        ChannelType::GuildCategory => "category",
        ChannelType::GuildAnnouncement => "type_announcement",
        ChannelType::GuildStageVoice => "type_stage",
        ChannelType::GuildForum => "type_forum",
        ChannelType::GuildMedia => "type_media",
        _ => "",
    };
    let named = if named.is_empty() {
        u8::from(kind).to_string()
    } else {
        text(lang, named)
    };
    said_with(lang, "y5_advancedLogs_type_line", &[("type", &named)])
}

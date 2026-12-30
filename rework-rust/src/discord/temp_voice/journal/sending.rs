//! Sends an entry of the voice journal where the server chose, in the shape it chose, and
//! keeps it for the dashboard (`logDispatch.ts`, `sendLogEmbed`).
use runique::prelude::*;

use base_bot::told::live_updates::{AUDIT_LOGS, tell_pages};
use base_discord::requests::messages::{Embed, Message, post};
use base_writing::sent_values::{cut_text, length};
use entities_servers::guild_log_event_config as event_setting;
use entities_settings::{dashboard_audit_log as line, dashboard_feature_config as module_setting};
use guild_discord_logs::publication_settings::{self, Places, PublicationSettings};

use crate::around::Around;

/// The event of the journals it is, and its family.
const EVENT: &str = "voice_panel";
const FAMILY: &str = "voice";
const LOGS: &str = "logs";

const LONGEST_DETAILS: usize = 2000;
const LONGEST_DESCRIPTION: usize = 4096;
const LONGEST_TEXT: usize = 2000;

pub async fn send(
    around: &Around,
    embed: Embed,
    tag: &str,
    channel_id: &str,
    category_id: Option<&str>,
) {
    let guild_id = around.guild_id.as_str();
    let read = tokio::try_join!(
        event_settings(around.db(), guild_id),
        publication_settings::saved(around.db(), guild_id),
        publication_settings::places(around.db(), guild_id),
        is_module_on(around.db(), guild_id),
    );
    let (event, saved, places, is_on) = match read {
        Ok(read) => read,
        Err(error) => {
            tracing::warn!(%error, guild_id, "journal vocal non envoyé");
            return;
        }
    };
    let is_ignored = |id: &str| places.ignored.iter().any(|ignored| ignored == id);
    let (is_published, own) = event;
    if is_ignored(channel_id) || category_id.is_some_and(is_ignored) || !is_published {
        return;
    }
    let destination = destination(own, &saved, &places, is_on);

    keep(around, &embed, tag, channel_id).await;
    // It may be gone since it was chosen.
    let server = around.server();
    let is_there = |id: &String| {
        let channel = server.channel(id);
        channel.is_some_and(|channel| channel.takes_messages())
    };
    if let Some(destination) = destination.filter(is_there) {
        let message = shaped(embed, &saved.format);
        if let Err(error) = post(&destination, &message).await {
            tracing::warn!(%error, guild_id, channel_id = destination, "journal vocal non posté");
        }
    }
}

/// Whether the event is published, as it is until the server says otherwise, and the
/// channel chosen for it alone.
async fn event_settings(db: &ADb, guild_id: &str) -> Result<(bool, Option<String>), DbErr> {
    let row = search!(event_setting::Entity => GuildId eq guild_id, EventType eq EVENT);
    let row = row.first(db).await?;
    Ok(row.map_or((true, None), |row| (row.enabled, row.channel_id)))
}

async fn is_module_on(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let row = search!(module_setting::Entity => GuildId eq guild_id, FeatureKey eq LOGS);
    Ok(row.first(db).await?.is_none_or(|row| row.enabled))
}

/// The channel of the event, else of the voice journals, else of all of them, which follows
/// the switch of the module.
fn destination(
    own: Option<String>,
    saved: &PublicationSettings,
    places: &Places,
    is_module_on: bool,
) -> Option<String> {
    let usual = places.usual.as_ref().filter(|_| is_module_on);
    own.filter(|id| !id.is_empty())
        .or_else(|| saved.category_channels.get(FAMILY).cloned())
        .or_else(|| usual.cloned())
}

/// The line of the dashboard, which keeps every field, even without a channel to post in.
async fn keep(around: &Around, embed: &Embed, tag: &str, channel_id: &str) {
    let fields = embed.fields.iter();
    let details = fields.map(|(name, value, _)| format!("{name}: {}", on_one_line(value)));
    let details = details.collect::<Vec<_>>().join(" | ");
    let action = embed
        .title
        .trim_start_matches(|c: char| !c.is_alphanumeric());
    let line = line::ActiveModel {
        guild_id: Set(around.guild_id.clone()),
        channel_id: Set(Some(channel_id.to_string())),
        user: Set(tag.to_string()),
        action: Set(action.trim().to_string()),
        context: Set(around.server().name.clone()),
        module: Set("Logs avancés".to_string()),
        event_type: Set("Discord".to_string()),
        details: Set(cut_text(&details, LONGEST_DETAILS).to_string()),
        ..Default::default()
    };
    match line.insert(around.db()).await {
        Ok(_) => tell_pages(&around.guild_id, AUDIT_LOGS),
        Err(error) => {
            let guild_id = &around.guild_id;
            tracing::warn!(%error, guild_id, "journal vocal non gardé pour le tableau de bord");
        }
    }
}

/// The three looks of `packages/shared/src/logEvents/render.ts`.
fn shaped(mut embed: Embed, format: &str) -> Message {
    let description = embed.description.take();
    match format {
        "framed" => {
            let fields = std::mem::take(&mut embed.fields).into_iter();
            let blocks = fields.map(|(name, value, _)| {
                let lines = value.split('\n').map(|line| format!("> {line}"));
                format!("**{name}**\n{}", lines.collect::<Vec<_>>().join("\n"))
            });
            let blocks: Vec<String> = description.into_iter().chain(blocks).collect();
            embed.description = Some(cut(&blocks.join("\n\n"), LONGEST_DESCRIPTION));
            Message::embed(embed)
        }
        "compact" => {
            let author = embed.author.map(|author| format!("par {}", author.name));
            let fields = embed.fields.into_iter();
            let fields = fields.map(|(name, value, _)| format!("{name} : {value}"));
            let parts = std::iter::once(format!("**{}**", embed.title))
                .chain(author)
                .chain(description)
                .chain(fields);
            let parts: Vec<String> = parts.map(|part| on_one_line(&part)).collect();
            Message::text(cut(&parts.join(" · "), LONGEST_TEXT))
        }
        _ => {
            embed.description = description;
            Message::embed(embed)
        }
    }
}

fn on_one_line(text: &str) -> String {
    let lines = text.split('\n').map(str::trim);
    let lines = lines.filter(|line| !line.is_empty());
    lines.collect::<Vec<_>>().join(" ")
}

fn cut(text: &str, longest: usize) -> String {
    if length(text) <= longest {
        text.to_string()
    } else {
        format!("{}…", cut_text(text, longest - 1))
    }
}

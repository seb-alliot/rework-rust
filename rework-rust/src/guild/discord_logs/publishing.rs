//! Where the bot publishes an event of its own journals, and in which shape
//! (`logDispatch.ts`, `sendLogEmbed`). Unlike the alerts of `event_channel`, they follow the
//! switch of the module and the channels left out.
use runique::prelude::*;

use crate::{
    LOGS,
    event_channel::{family_of, setting_of},
    publication_settings::{self, Places, PublicationSettings},
};
use base_discord::requests::messages::{Embed, Message};
use base_writing::sent_values::{cut_text, length};
use entities_settings::dashboard_feature_config as module_setting;

const LONGEST_DESCRIPTION: usize = 4096;
const LONGEST_TEXT: usize = 2000;

pub struct Route {
    /// `None` when the server has nowhere for it: only the dashboard keeps it then.
    pub channel_id: Option<String>,
    /// The look the server chose, for [`shaped`].
    pub format: String,
}

/// The way of the event `kind`, which happened in `sources`: a channel, and what it is in.
/// `None` when the server doesn't publish it or left one of them out.
pub async fn route(
    db: &ADb,
    guild_id: &str,
    kind: &str,
    sources: &[impl AsRef<str>],
) -> Result<Option<Route>, DbErr> {
    let ((is_published, own), saved, places, is_on) = tokio::try_join!(
        setting_of(db, guild_id, kind),
        publication_settings::saved(db, guild_id),
        publication_settings::places(db, guild_id),
        is_module_on(db, guild_id),
    )?;
    let is_ignored = |id: &str| places.ignored.iter().any(|ignored| ignored == id);
    if !is_published || sources.iter().any(|id| is_ignored(id.as_ref())) {
        return Ok(None);
    }
    Ok(Some(Route {
        channel_id: destination(own, kind, &saved, &places, is_on),
        format: saved.format,
    }))
}

async fn is_module_on(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let row = search!(module_setting::Entity => GuildId eq guild_id, FeatureKey eq LOGS);
    Ok(row.first(db).await?.is_none_or(|row| row.enabled))
}

/// The channel of the event, else of its family, else of all the journals, which follows
/// the switch of the module.
fn destination(
    own: Option<String>,
    kind: &str,
    saved: &PublicationSettings,
    places: &Places,
    is_module_on: bool,
) -> Option<String> {
    let usual = places.usual.as_ref().filter(|_| is_module_on);
    own.filter(|id| !id.is_empty())
        .or_else(|| saved.category_channels.get(family_of(kind)).cloned())
        .or_else(|| usual.cloned())
}

/// The three looks of `packages/shared/src/logEvents/render.ts`.
pub fn shaped(mut embed: Embed, format: &str) -> Message {
    if !matches!(format, "framed" | "compact") {
        return Message::embed(embed);
    }
    let description = embed.description.take();
    let description = description.map(|text| text.trim().to_string());
    let description = description.filter(|text| !text.is_empty());
    if format == "framed" {
        let fields = std::mem::take(&mut embed.fields).into_iter();
        let blocks = fields.map(|(name, value, _)| {
            let lines = value.split('\n').map(|line| format!("> {line}"));
            format!("**{name}**\n{}", lines.collect::<Vec<_>>().join("\n"))
        });
        let blocks: Vec<String> = description.into_iter().chain(blocks).collect();
        let whole = cut(&blocks.join("\n\n"), LONGEST_DESCRIPTION);
        embed.description = Some(whole).filter(|text| !text.is_empty());
        return Message::embed(embed);
    }
    let title = Some(embed.title).filter(|title| !title.is_empty());
    let author = embed.author.map(|author| format!("par {}", author.name));
    let fields = embed.fields.into_iter();
    let fields = fields.map(|(name, value, _)| format!("{name} : {value}"));
    let parts = title.map(|title| format!("**{title}**")).into_iter();
    let parts = parts.chain(author).chain(description).chain(fields);
    let parts: Vec<String> = parts.map(|part| on_one_line(&part)).collect();
    Message::text(cut(&parts.join(" · "), LONGEST_TEXT))
}

/// Its lines one after the other, without the empty ones.
pub fn on_one_line(text: &str) -> String {
    let lines = text.split('\n').map(str::trim);
    let lines = lines.filter(|line| !line.is_empty());
    lines.collect::<Vec<_>>().join(" ")
}

/// `text`, its end replaced by three dots when it is longer.
pub fn cut(text: &str, longest: usize) -> String {
    if length(text) <= longest {
        text.to_string()
    } else {
        format!("{}…", cut_text(text, longest - 1))
    }
}

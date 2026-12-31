//! Where the bot publishes an event of its own journals, and in which shape
//! (`logDispatch.ts`, `sendLogEmbed`). Unlike the alerts of `event_channel`, they follow the
//! switch of the module and the channels left out.
use runique::prelude::*;

use crate::{event_channel::family_of, kept_publication::Publication};
use base_discord::requests::messages::{Embed, Message};
use base_writing::sent_values::{cut_text, length};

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
    let known = Publication::lately(db, guild_id).await?;
    let is_ignored = |id: &str| known.places.ignored.iter().any(|ignored| ignored == id);
    if !known.publishes(kind) || sources.iter().any(|id| is_ignored(id.as_ref())) {
        return Ok(None);
    }
    Ok(Some(Route {
        channel_id: destination(&known, kind),
        format: known.settings.format.clone(),
    }))
}

/// The channel of the event, else of its family, else of all the journals, which follows
/// the switch of the module.
fn destination(known: &Publication, kind: &str) -> Option<String> {
    let usual = known.places.usual.as_ref();
    let channel = known
        .own_channel(kind)
        .or_else(|| known.settings.category_channels.get(family_of(kind)))
        .or_else(|| usual.filter(|_| known.is_module_on));
    channel.cloned()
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

//! An event told by the journals: in the channel the server chose for it, and on the
//! dashboard.
pub mod lines;
mod summary;

use runique::prelude::*;
use runique::translation::Lang;

use base_discord::{
    requests::{
        attached_files::AttachedFile,
        messages::{
            Author, Embed, Message,
            components::{Button, Component},
            post,
        },
    },
    server_content::{channels, server},
};
use base_writing::sent_values::cut_text;
use discord_shared::{language::said, places};
use guild_discord_logs::publishing::{self, Route};

use self::lines::Line;
use crate::known_names;

/// Discord's own limits.
const LONGEST_VALUE: usize = 1024;
const MOST_FIELDS: usize = 25;

/// Who did it.
#[derive(Clone)]
pub struct Who {
    pub id: String,
    pub tag: String,
    /// Given on Discord with what they did.
    pub reason: Option<String>,
}

impl Who {
    /// The dashboard finds the member in it. Of who had a bot act, only the name may be
    /// known: their `id` is then empty.
    pub fn named(&self) -> String {
        if self.id.is_empty() {
            return self.tag.clone();
        }
        format!("{} (<@{}>)", self.tag, self.id)
    }
}

pub struct Entry {
    pub guild: u64,
    /// Where it happened: a server may leave the channel out. `None` for what happens in
    /// none, or to the channel itself.
    pub channel: Option<u64>,
    /// Which event of the journals it is.
    pub kind: &'static str,
    pub embed: Embed,
    pub by: Option<Who>,
    /// One under the other.
    pub buttons: Vec<Button>,
    pub files: Vec<AttachedFile>,
}

/// Tells it. Nothing depends on it: a failure is only told in the logs.
pub async fn tell(db: &ADb, lang: Lang, mut entry: Entry) {
    let guild_id = entry.guild.to_string();
    let sources = match entry.channel {
        Some(channel) => {
            let place = places::counted_in(channel, None).await;
            vec![channel.to_string(), place.to_string()]
        }
        None => Vec::new(),
    };
    let route = publishing::route(db, &guild_id, entry.kind, &sources).await;
    let Route { channel_id, format } = match route {
        Ok(Some(route)) => route,
        Ok(None) => return,
        Err(error) => {
            tracing::warn!(%error, guild_id, kind = entry.kind, "journal non envoyé");
            return;
        }
    };
    if let Some(who) = &entry.by {
        sign(&mut entry.embed, who, lang);
    }

    let by = entry.by.as_ref().map(Who::named);
    let line = Line {
        guild_id: guild_id.clone(),
        channel_id: channel_id.clone(),
        user: by.unwrap_or_else(|| "Système".to_string()),
        action: summary::action(&entry.embed),
        context: known_names::of_server(entry.guild).await,
        module: "Logs avancés",
        details: summary::details(&entry.embed),
    };
    lines::add(db, line);

    let Some(channel_id) = channel_id else {
        return;
    };
    if !is_there(&guild_id, &channel_id).await {
        return;
    }
    let mut message = publishing::shaped(entry.embed, &format);
    if !entry.buttons.is_empty() {
        let rows = entry.buttons.into_iter();
        let rows = rows.map(|button| Component::buttons(vec![button]));
        message = message.with_components(rows.collect());
    }
    let message = Message {
        // Discord wouldn't show them under containers.
        keeps_embeds: !entry.files.is_empty(),
        files: entry.files,
        ..message
    };
    if let Err(error) = post(&channel_id, &message).await {
        tracing::warn!(%error, guild_id, channel_id, "journal non posté");
    }
}

/// Names who did it above the title, with the reason they gave.
fn sign(embed: &mut Embed, who: &Who, lang: Lang) {
    embed.author.get_or_insert_with(|| Author {
        name: who.tag.clone(),
        url: None,
    });
    let reason = who.reason.as_deref().map(str::trim).unwrap_or_default();
    let label = said(lang, "y5_advancedLogs_reason");
    let is_told = embed.fields.iter().any(|(name, ..)| *name == label);
    if !reason.is_empty() && !is_told && embed.fields.len() < MOST_FIELDS {
        let reason = cut_text(reason, LONGEST_VALUE).to_string();
        embed.fields.push((label, reason, false));
    }
}

/// The channel may be gone since it was chosen. A thread put away is missing from the
/// server: Discord is asked for it.
async fn is_there(guild_id: &str, channel_id: &str) -> bool {
    if let Ok(server) = server::server(guild_id).await
        && let Some(server) = (*server).as_ref()
        && let Some(channel) = server.channel(channel_id)
    {
        return channel.takes_messages();
    }
    match channels::to_write_in(guild_id, channel_id).await {
        Ok(found) => found.is_some(),
        Err(error) => {
            tracing::warn!(%error, guild_id, channel_id, "salon des journaux non vérifié");
            false
        }
    }
}

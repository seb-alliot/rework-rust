//! The form of the search, and the messages it found.
use chrono_tz::Tz;
use runique::prelude::{serde_json, *};

use super::{
    Asked, PATH,
    bot_answers::{Channels, Found},
    recording::settings_address,
};
use base::common::web::response::Failure;
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use guild_message_logs as message_logs;
use tools::{
    discord::discord_text::{Piece, mentioned_members},
    forms::form_choices::{Choice, SelectOption},
    page::page_links::link_to,
    writing::translated_texts::{number, text_with},
};

pub(super) const PAGE_SIZE: u32 = 50;

/// Under it, the page says that the recording has just begun.
pub(super) const FEW_MESSAGES: i64 = 50;

#[derive(Serialize)]
pub(super) struct Form {
    query: String,
    pub(super) author_id: String,
    channels: Vec<SelectOption>,
    authors: Vec<SelectOption>,
    orders: Vec<SelectOption>,
    pub(super) has_attachment: bool,
    pub(super) include_deleted: bool,
    /// How many of them are in use.
    filters: usize,
    found: String,
    messages: Vec<Shown>,
    next: Option<String>,
}

#[derive(Serialize)]
pub(super) struct Shown {
    pub(super) id: String,
    pub(super) channel: String,
    /// The message in Discord, unless it was deleted.
    pub(super) href: Option<String>,
    pub(super) author: String,
    pub(super) author_href: Option<String>,
    pub(super) avatar_url: Option<String>,
    pub(super) date: String,
    pub(super) is_edited: bool,
    pub(super) is_deleted: bool,
    pub(super) content: Vec<Piece>,
    pub(super) images: Vec<File>,
    pub(super) files: Vec<File>,
}

#[derive(Serialize)]
pub(super) struct File {
    pub(super) name: String,
    pub(super) url: String,
}

/// The page as it is shown.
pub(super) fn address_of(guild_id: &str, in_settings: bool, asked: &Asked) -> String {
    if in_settings {
        return settings_address(guild_id);
    }
    format!("{}?{}", link_to(guild_id, PATH), asked.here())
}

pub(super) async fn search(
    engine: &AEngine,
    visit: &Visit,
    asked: Asked,
    places: &[Choice],
    address: &str,
    zone: &Tz,
) -> Result<Form, Failure> {
    let query = asked.query();
    let offset = asked.offset.unwrap_or_default();
    let (db, guild_id) = (&engine.db, visit.guild_id());
    let wanted = asked.search(offset);
    let (found, channels, roles) = tokio::join!(
        message_logs::find_messages(db, guild_id, &wanted),
        message_logs::channels(db, guild_id, ""),
        async { server_choices::roles(visit).await.unwrap_or_default() },
    );
    let found: Found = serde_json::from_value(found?)?;
    let Channels { channels } = serde_json::from_value(channels?)?;
    let mentioned: Vec<_> = found
        .messages
        .iter()
        .flat_map(|message| mentioned_members(&message.content))
        .collect();
    let names: HashMap<_, _> = named_members::members(visit, &mentioned)
        .await
        .into_iter()
        .map(|(id, member)| (id, format!("@{}", member.display_name)))
        .chain(
            places
                .iter()
                .chain(&roles)
                .map(|place| (place.id.clone(), place.name.clone())),
        )
        .collect();
    let count = number(found.total);
    let count = if found.total_capped {
        format!("{count}+")
    } else {
        count
    };
    Ok(Form {
        filters: asked.filters(),
        found: text_with("ms_results_count", &[("count", &count)]),
        next: found
            .has_more
            .then(|| format!("{address}?{query}offset={}", offset + PAGE_SIZE)),
        channels: std::iter::once(SelectOption::of(
            "",
            "ms_all_channels",
            asked.channel_id.is_empty(),
        ))
        .chain(channels.into_iter().map(|channel| SelectOption {
            label: format!("#{} ({})", channel.channel_name, number(channel.count)),
            picked: channel.channel_id == asked.channel_id,
            value: channel.channel_id,
        }))
        .collect(),
        authors: [
            ("", "ms_authors_all"),
            ("false", "ms_humans_only"),
            ("true", "ms_bots_only"),
        ]
        .map(|(value, name)| SelectOption::of(value, name, value == asked.is_bot))
        .into(),
        orders: [("", "ms_newer_first"), ("asc", "ms_older_first")]
            .map(|(value, name)| SelectOption::of(value, name, value == asked.order))
            .into(),
        has_attachment: asked.has_attachment.is_some(),
        include_deleted: asked.include_deleted.is_some(),
        query: asked.q,
        author_id: asked.author_id,
        messages: found
            .messages
            .into_iter()
            .map(|message| message.shown(visit.guild_id(), &names, zone))
            .collect(),
    })
}

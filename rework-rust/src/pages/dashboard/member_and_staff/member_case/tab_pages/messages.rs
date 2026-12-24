//! The tab « Messages »: what the bot recorded of the member, searched in the
//! address.
use runique::prelude::serde_json::{self, Value, json};
use runique::prelude::*;

use crate::member_case::{Asked, Case};
use base::common::{web::response::Failure, writing::format::is_discord_id};
use guild_message_logs::{self as message_logs, Search};
use pages_core::dashboard::shared::{
    discord::{
        discord_conversation::{Conversation, ShownMessage},
        logged_messages::{entities, mentioned},
    },
    forms::form_choices::SelectOption,
    page::page_links::query_of,
    writing::translated_texts::{number, text_with},
};

const PAGE_SIZE: u64 = 20;

/// What `message_logs::found` answers.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    messages: Vec<Message>,
    total: i64,
    total_capped: bool,
    has_more: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Message {
    id: String,
    channel_id: String,
    channel_name: String,
    message_id: String,
    content: String,
    has_attachment: bool,
    attachments: Option<Vec<Attachment>>,
    created_at: DateTime<Utc>,
    edited_at: Option<String>,
    deleted_at: Option<String>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attachment {
    name: Option<String>,
    url: String,
    content_type: Option<String>,
}

#[derive(Default, Deserialize)]
struct Channels {
    channels: Vec<Channel>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Channel {
    channel_id: String,
    channel_name: String,
    count: i64,
}

#[derive(Serialize)]
pub struct MessagesTab {
    address: String,
    q: String,
    channels: Vec<SelectOption>,
    from: String,
    to: String,
    includes_deleted: bool,
    messages: Vec<Shown>,
    /// `1 - 20 sur 154 messages`, when there is more than a page.
    range: Option<String>,
    before: Option<String>,
    after: Option<String>,
}

#[derive(Serialize)]
struct Shown {
    channel: String,
    /// When it was deleted.
    deleted: Option<String>,
    /// In Discord, unless it was.
    href: Option<String>,
    /// The message alone, as `discord_conversation` takes them.
    drawn: Vec<ShownMessage>,
    is_empty: bool,
    has_files: bool,
}

impl MessagesTab {
    pub async fn ask(case: &Case<'_>, engine: &AEngine, asked: &Asked) -> Result<Self, Failure> {
        let read = |value: &Option<String>| value.as_deref().unwrap_or_default().trim().to_string();
        let offset: u64 = read(&asked.offset).parse().unwrap_or_default();
        let includes_deleted = asked.filtered.is_none() || asked.deleted.is_some();
        let channel = Some(read(&asked.channel)).filter(|id| is_discord_id(id));
        let search = Search {
            q: read(&asked.q),
            channel_id: channel.unwrap_or_default(),
            author_id: case.id.to_string(),
            include_deleted: includes_deleted.to_string(),
            from: read(&asked.from),
            to: read(&asked.to),
            order: "desc".to_string(),
            limit: PAGE_SIZE.to_string(),
            offset: offset.to_string(),
            ..Default::default()
        };
        let (db, guild_id) = (&engine.db, case.visit.guild_id());
        // Who doesn't see the logs finds no message, as the API answers nothing.
        let (found, channels) = match message_logs::check_read(db, &case.visit.member).await {
            Err(Failure::Refused(..)) => (Found::default(), Channels::default()),
            checked => {
                checked?;
                let (found, channels) = tokio::join!(
                    message_logs::find_messages(db, guild_id, &search),
                    message_logs::channels(db, guild_id, case.id),
                );
                (
                    serde_json::from_value(found?)?,
                    serde_json::from_value(channels?)?,
                )
            }
        };
        let address = case.tab("messages");
        let page_at = |offset: u64| {
            let offset = offset.to_string();
            let filters: [(&str, &str); 6] = [
                ("q", search.q.as_str()),
                ("channel", &search.channel_id),
                ("from", &search.from),
                ("to", &search.to),
                ("filtered", if includes_deleted { "" } else { "1" }),
                ("offset", if offset == "0" { "" } else { offset.as_str() }),
            ];
            format!("{address}{}", query_of(&filters))
        };
        let shown = found.messages.len() as u64;
        let total = number(found.total);
        let range = (offset > 0 || found.has_more).then(|| {
            text_with(
                "mcm_pagination_range",
                &[
                    ("from", &(offset + 1).to_string()),
                    ("to", &(offset + shown).to_string()),
                    (
                        "total",
                        &if found.total_capped {
                            format!("{total}+")
                        } else {
                            total
                        },
                    ),
                ],
            )
        });
        let written: Vec<&str> = found
            .messages
            .iter()
            .map(|message| message.content.as_str())
            .collect();
        let entities = entities(mentioned(case.visit, &written).await);
        Ok(Self {
            range,
            before: (offset > 0).then(|| page_at(offset.saturating_sub(PAGE_SIZE))),
            after: found.has_more.then(|| page_at(offset + PAGE_SIZE)),
            channels: std::iter::once(SelectOption::of(
                "",
                "mcm_all_channels",
                search.channel_id.is_empty(),
            ))
            .chain(channels.channels.into_iter().map(|channel| SelectOption {
                label: format!("#{} ({})", channel.channel_name, channel.count),
                picked: channel.channel_id == search.channel_id,
                value: channel.channel_id,
            }))
            .collect(),
            messages: found
                .messages
                .into_iter()
                .map(|message| message.shown(case, &entities))
                .collect::<Result<_, _>>()?,
            address,
            q: search.q,
            from: search.from,
            to: search.to,
            includes_deleted,
        })
    }
}

impl Message {
    fn shown(self, case: &Case<'_>, entities: &Value) -> Result<Shown, Failure> {
        let profile = case.profile();
        let files: Vec<_> = self
            .attachments
            .unwrap_or_default()
            .into_iter()
            .enumerate()
            .map(|(place, file)| {
                json!({
                    "id": format!("{}-{place}", self.id),
                    "filename": file.name.unwrap_or_else(|| "file".to_string()),
                    "content_type": file.content_type,
                    "url": file.url,
                    "proxy_url": file.url,
                })
            })
            .collect();
        let has_shown_files = !files.is_empty();
        let author = json!({
            "displayName": case.name,
            "avatarUrl": profile
                .and_then(|profile| profile.avatar_url.as_deref())
                .unwrap_or_default(),
            "bot": profile.is_some_and(|profile| profile.is_bot),
        });
        let mut authors = json!({});
        authors[case.id] = author;
        let conversation: Conversation = serde_json::from_value(json!({
            "messages": [{
                "id": self.message_id,
                "author": { "id": case.id, "username": case.name },
                "content": self.content,
                "timestamp": self.created_at,
                "edited_timestamp": self.edited_at,
                "attachments": files,
            }],
            "entities": entities,
            "authors": authors,
        }))?;
        Ok(Shown {
            href: self.deleted_at.is_none().then(|| {
                format!(
                    "https://discord.com/channels/{}/{}/{}",
                    case.visit.guild_id(),
                    self.channel_id,
                    self.message_id
                )
            }),
            channel: self.channel_name,
            deleted: self.deleted_at,
            is_empty: self.content.is_empty() && !has_shown_files,
            has_files: self.has_attachment,
            drawn: conversation.shown(case.zone),
        })
    }
}

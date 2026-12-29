//! What the bot answers about the messages recorded.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    recording::{Progress, Settings},
    search_form::{File, Shown},
};
use guild_message_logs::formulaires::RecordingSettings;
use tools::{
    discord::discord_text::pieces_naming,
    page::page_links::link_to,
    writing::translated_texts::{day_and_time, number, text, text_with},
};

/// What `guild::message_logs::found` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Found {
    pub(super) messages: Vec<Message>,
    pub(super) total: i64,
    pub(super) total_capped: bool,
    pub(super) has_more: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Message {
    pub(super) id: String,
    pub(super) channel_id: String,
    pub(super) channel_name: String,
    message_id: String,
    pub(super) author_id: String,
    author_name: String,
    author_avatar: Option<String>,
    pub(super) is_bot: bool,
    pub(super) content: String,
    attachments: Option<Vec<Attachment>>,
    created_at: DateTime<Utc>,
    edited_at: Option<DateTime<Utc>>,
    deleted_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Attachment {
    name: Option<String>,
    url: String,
    content_type: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Channels {
    pub(super) channels: Vec<Channel>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Channel {
    pub(super) channel_id: String,
    pub(super) channel_name: String,
    pub(super) count: i64,
}

/// What `guild::message_logs::state` gives.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Recording {
    pub(super) total: i64,
    pub(super) enabled: bool,
    retention_days: i64,
    cache_enabled: bool,
    pub(super) status: Option<Indexing>,
}

/// The reading of the messages sent before the recording was turned on.
#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub(super) struct Indexing {
    pub(super) status: String,
    pub(super) error: Option<String>,
    scraped_channels_count: i64,
    total_channels_count: i64,
    scraped_messages_count: i64,
    current_channel_name: String,
}

impl Recording {
    pub(super) fn progress(&self) -> Option<Progress> {
        let status = self
            .status
            .as_ref()
            .filter(|status| status.status == "IN_PROGRESS")?;
        let channel = Some(status.current_channel_name.as_str())
            .filter(|name| !name.is_empty())
            .unwrap_or("…");
        Some(Progress {
            text: text_with(
                "ms_indexing_desc",
                &[("days", &self.retention_days.to_string())],
            ),
            facts: vec![
                format!("{} #{channel}", text("ms_current_channel")),
                format!(
                    "{} {} / {}",
                    text("ms_channels_scraped"),
                    status.scraped_channels_count,
                    status.total_channels_count
                ),
                format!(
                    "{} {}",
                    text("ms_messages_imported"),
                    number(status.scraped_messages_count)
                ),
            ],
        })
    }

    pub(super) fn settings(self, form: RecordingSettings, action: String) -> Settings {
        let state = if self.enabled {
            "common_enabled"
        } else {
            "common_disabled"
        };
        Settings {
            label: format!("{} {}", text("ms_logging_label"), text(state)),
            recorded: text_with("ms_messages_recorded", &[("count", &number(self.total))]),
            is_cached: self.cache_enabled,
            form,
            action,
        }
    }
}

impl Message {
    pub(super) fn shown(self, guild_id: &str, names: &HashMap<String, String>, zone: &Tz) -> Shown {
        let (images, files): (Vec<_>, Vec<_>) = self
            .attachments
            .unwrap_or_default()
            .into_iter()
            .filter(|file| file.url.starts_with("https://"))
            .partition(|file| {
                file.content_type
                    .as_deref()
                    .is_some_and(|kind| kind.starts_with("image/"))
            });
        let files_of = |files: Vec<Attachment>| -> Vec<_> {
            files
                .into_iter()
                .map(|file| File {
                    name: file.name.unwrap_or_else(|| "file".to_string()),
                    url: file.url,
                })
                .collect()
        };
        Shown {
            channel: format!("#{}", self.channel_name),
            href: self.deleted_at.is_none().then(|| {
                format!(
                    "https://discord.com/channels/{guild_id}/{}/{}",
                    self.channel_id, self.message_id
                )
            }),
            author_href: (!self.is_bot)
                .then(|| link_to(guild_id, &format!("/members/{}", self.author_id))),
            avatar_url: self
                .author_avatar
                .filter(|avatar| avatar.starts_with("https://")),
            author: self.author_name,
            date: day_and_time(&self.created_at, zone),
            is_edited: self.edited_at.is_some(),
            is_deleted: self.deleted_at.is_some(),
            content: pieces_naming(&self.content, names),
            images: files_of(images),
            files: files_of(files),
            id: self.id,
        }
    }
}

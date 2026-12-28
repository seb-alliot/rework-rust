//! The messages found, as `_messages.html` shows them.
use std::cmp::Reverse;

use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    bot_answers::{Answer, Attachment, Embed, Message, Sticker},
    counted, counted_with,
};
use tools::writing::{
    kept_texts::kept_texts,
    local_dates::{LocalDate, Written},
    translated_texts::{Texts, text},
};

const TEXTS: &[&str] = &[
    "sev_all_channels",
    "sev_channel_filters_aria",
    "sev_deleted_badge",
    "sev_deselect_all",
    "sev_edit_search",
    "sev_filter_by_channel",
    "sev_generating_transcript",
    "sev_messages_found_aria",
    "sev_no_recent_message",
    "sev_no_text",
    "sev_one_transcript_per_channel",
    "sev_select_all",
    "sev_add_to_transcript",
    "sev_selected_one",
    "sev_selected_other",
    "sev_displayed_one",
    "sev_displayed_other",
];

/// What `_messages.html` shows.
#[derive(Serialize)]
pub(super) struct FoundMessages {
    /// Where the messages picked are sent.
    address: String,
    sanction: String,
    target: String,
    title: String,
    scanned: String,
    /// Why there may be none, when there is none.
    none_hint: String,
    warning: String,
    channels: Vec<ShownChannel>,
    messages: Vec<ShownMessage>,
    text: &'static Texts,
}

#[derive(Serialize)]
struct ShownChannel {
    id: String,
    name: String,
    count: usize,
}

#[derive(Serialize)]
struct ShownMessage {
    channel_id: String,
    channel: String,
    date: LocalDate,
    #[serde(skip)]
    sent_at: DateTime<Utc>,
    id: String,
    content: String,
    is_deleted: bool,
    attachments: Vec<Attachment>,
    stickers: Vec<Sticker>,
    embeds: Vec<Embed>,
}

impl FoundMessages {
    /// The messages of all the channels together, the last ones first.
    pub(super) fn of(found: Answer, address: String, sanction: String, zone: &Tz) -> Self {
        let target = if found.target_tag.is_empty() {
            text("sev_target_fallback")
        } else {
            found.target_tag
        };
        let searched = found.searched_channel_count;
        let with_messages = found.channels.len().to_string();
        let warnings = [
            ("sev_failed_channels", found.failed_channel_count),
            ("sev_truncated", found.truncated_channel_count),
        ];
        let warnings = warnings.into_iter().filter(|(_, count)| *count > 0);
        let warnings: Vec<String> = warnings.map(|(name, count)| counted(name, count)).collect();
        let channels: Vec<ShownChannel> = found
            .channels
            .iter()
            .map(|channel| ShownChannel {
                id: channel.channel_id.clone(),
                name: channel.channel_name.clone(),
                count: channel.messages.len(),
            })
            .collect();
        let mut messages: Vec<ShownMessage> = found
            .channels
            .into_iter()
            .flat_map(|channel| {
                let (id, name) = (channel.channel_id, channel.channel_name);
                let messages = channel.messages.into_iter();
                messages.map(move |message| ShownMessage::of(message, &id, &name, zone))
            })
            .collect();
        messages.sort_by_key(|message| Reverse(message.sent_at));
        Self {
            address,
            sanction,
            title: counted_with("sev_messages_from", messages.len(), &[("target", &target)]),
            scanned: counted_with(
                "sev_channels_scanned",
                searched,
                &[("withMessages", &with_messages)],
            ),
            target,
            none_hint: counted("sev_empty_hint", searched),
            warning: warnings.join(" · "),
            channels,
            messages,
            text: kept_texts(TEXTS),
        }
    }
}

impl ShownMessage {
    fn of(message: Message, channel_id: &str, channel: &str, zone: &Tz) -> Self {
        Self {
            channel_id: channel_id.to_string(),
            channel: channel.to_string(),
            date: LocalDate::of(&message.created_at, Written::DayAndTime, zone),
            sent_at: message.created_at,
            id: message.id,
            content: message.content.unwrap_or_default(),
            is_deleted: message.deleted.unwrap_or_default(),
            attachments: message.attachments,
            stickers: message.stickers,
            embeds: message.embeds,
        }
    }
}

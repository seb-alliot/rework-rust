//! A transcript read in place, and the messages a search found in it.
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::bot_answers::{Hits, Summary};
use base_writing::format::is_discord_id;
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use tools::{
    discord::discord_conversation::{Conversation, ShownMessage, user_name},
    writing::translated_texts::{number, text, text_with},
};

#[derive(Serialize)]
pub(super) struct ShownHits {
    pub(super) messages: Vec<ShownMessage>,
    /// `+ 3 autres messages…`, empty for none.
    more: String,
    label: String,
}

#[derive(Serialize)]
pub(super) struct Reader<'a> {
    pub(super) id: &'a str,
    pub(super) title: String,
    pub(super) subtitle: String,
    /// `None` when it can't be read.
    pub(super) messages: Option<Vec<ShownMessage>>,
    /// `42 messages`.
    pub(super) count: String,
    pub(super) participants: Vec<ShownMember>,
    /// What the search of the conversation starts with: that of the list.
    pub(super) search: &'a str,
    pub(super) public_page: String,
    pub(super) closes_to: &'a str,
    pub(super) confirm: String,
}

pub(super) fn confirm_of(summary: &Summary) -> String {
    format!(
        "{}\n\n{}",
        text_with(
            "e1_tickets_transcript_delete_title",
            &[("channel", &summary.channel_name)]
        ),
        text("e1_tickets_transcript_delete_desc")
    )
}

pub(super) fn hits_of(hits: &Hits, channel: &str, zone: &Tz) -> ShownHits {
    let left = hits.total - hits.conversation.messages.len() as i64;
    ShownHits {
        messages: hits.conversation.shown(zone),
        more: if left > 0 {
            text_with("tkr2_hit_more", &[("count", &number(left))])
        } else {
            String::new()
        },
        label: text_with("tkr2_hit_open", &[("channel", channel)]),
    }
}

/// Who writes in it, in the order they first do; the file of those who have one.
pub(super) fn participants(
    conversation: &Conversation,
    files: &MemberFiles<'_>,
) -> Vec<ShownMember> {
    let mut seen: Vec<ShownMember> = Vec::new();
    for message in &conversation.messages {
        let id = &message.author.id;
        if seen.iter().any(|member| &member.id == id) {
            continue;
        }
        let author = conversation.author_of(message);
        let name = if author.name.is_empty() {
            user_name(&message.author)
        } else {
            author.name
        };
        let mut member = files.show(id, Some(name.as_str()), None);
        // The old transcripts have no real Discord id.
        if !is_discord_id(id) {
            member.file = None;
        }
        seen.push(member);
    }
    seen
}

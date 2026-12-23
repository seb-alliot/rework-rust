//! A message of the starboard, with what the staff can do of it.
use chrono_tz::Tz;
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{address, answer::Entry};
use crate::pages::dashboard::shared::{
    form_choices::Choice,
    shown_members::{MemberFiles, ShownMember},
    translated_texts::{date_and_time, text, text_with},
};

/// What the member may do of every message.
pub struct Reader<'a> {
    pub guild_id: &'a str,
    pub zone: Tz,
    pub files: MemberFiles<'a>,
    /// Takes a message away, or brings it back.
    pub settles: bool,
    pub may_manage: bool,
    /// Whose messages never get there.
    pub excluded: Vec<String>,
    pub channels: Vec<Choice>,
}

#[derive(Serialize)]
pub struct Card {
    id: String,
    author: ShownMember,
    place: String,
    /// `blocked` when the staff took it away, `removed` when its score fell.
    state: Option<&'static str>,
    image: Option<String>,
    excerpt: Option<String>,
    score: i64,
    /// Its best score, if it had a better one.
    peak: Option<String>,
    upvotes: i64,
    downvotes: i64,
    message: String,
    star: Option<String>,
    history: String,
    history_label: String,
    exclusion: Option<Exclusion>,
    /// The question to answer before it is taken away; `None` for who may not.
    removal: Option<String>,
}

/// What keeps its author away from the starboard.
#[derive(Serialize)]
struct Exclusion {
    body: String,
    confirms: String,
}

impl Reader<'_> {
    pub fn card(&self, entry: Entry) -> Card {
        let author = self.author(
            &entry.author_id,
            entry.author_name.as_deref(),
            entry.avatar_url.as_deref(),
        );
        let asks = |title: &str, question: &str, impacts: [&str; 2]| {
            let [first, second] = impacts.map(text);
            let title = text(title);
            let question = text_with(question, &[("name", &author.name)]);
            format!("{title}\n{question}\n• {first}\n• {second}")
        };
        let is_excluded = self.excluded.contains(&entry.author_id);
        Card {
            place: format!(
                "{} · {}",
                date_and_time(&entry.created_at, &self.zone),
                self.channel(Some(&entry.channel_id)),
            ),
            state: if entry.blocked {
                Some("blocked")
            } else {
                (!entry.on_board).then_some("removed")
            },
            image: entry.image_url.filter(|url| is_of_discord(url)),
            excerpt: entry.excerpt.filter(|excerpt| !excerpt.is_empty()),
            peak: (entry.peak_score > entry.score).then(|| {
                text_with(
                    "starboard_entry_peak",
                    &[("score", &entry.peak_score.to_string())],
                )
            }),
            history: address(self.guild_id, "/entries", &[("member", &entry.author_id)]),
            history_label: text_with("starboard_member_history", &[("name", &author.name)]),
            exclusion: (self.may_manage && !is_excluded).then(|| {
                let mut excluded = self.excluded.clone();
                excluded.push(entry.author_id.clone());
                Exclusion {
                    body: json!({ "blockedUserIds": excluded }).to_string(),
                    confirms: asks(
                        "starboard_exclude_title",
                        "starboard_exclude_desc",
                        [
                            "starboard_exclude_impact_discord",
                            "starboard_exclude_impact_undo",
                        ],
                    ),
                }
            }),
            removal: self.settles.then(|| {
                asks(
                    "starboard_block_title",
                    "starboard_block_desc",
                    [
                        "starboard_block_impact_discord",
                        "starboard_block_impact_votes",
                    ],
                )
            }),
            id: entry.id,
            score: entry.score,
            upvotes: entry.upvotes,
            downvotes: entry.downvotes,
            message: entry.message_url,
            star: entry.star_url,
            author,
        }
    }

    pub fn author(&self, id: &str, name: Option<&str>, avatar_url: Option<&str>) -> ShownMember {
        let gone = text("starboard_member_left");
        self.files.show(id, Some(name.unwrap_or(&gone)), avatar_url)
    }

    pub fn channel(&self, id: Option<&str>) -> String {
        named(id, &self.channels)
    }
}

/// The name of a channel, `channels` being empty when Discord doesn't answer.
pub fn named(id: Option<&str>, channels: &[Choice]) -> String {
    let Some(id) = id else {
        return text("starboard_channel_none");
    };
    match channels.iter().find(|channel| channel.id == id) {
        Some(channel) => channel.name.clone(),
        None if channels.is_empty() => "-".to_string(),
        None => text("starboard_channel_unknown"),
    }
}

/// An image from elsewhere would give the reader's address away: the rule of
/// `packages/shared/src/starboard/policy.ts`.
fn is_of_discord(url: &str) -> bool {
    let Some(host) = url
        .strip_prefix("https://")
        .and_then(|rest| rest.split(['/', '?', '#']).next())
    else {
        return false;
    };
    let numbered = host
        .strip_prefix("images-ext-")
        .and_then(|rest| rest.strip_suffix(".discordapp.net"));
    matches!(host, "cdn.discordapp.com" | "media.discordapp.net")
        || numbered.is_some_and(|number| {
            !number.is_empty() && number.bytes().all(|byte| byte.is_ascii_digit())
        })
}

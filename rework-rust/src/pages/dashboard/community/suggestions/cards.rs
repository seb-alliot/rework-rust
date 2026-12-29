//! A suggestion, with what the staff can do of it.
use runique::chrono::TimeDelta;
use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::{
    DEEDS, address,
    answer::{Status, Suggestion},
};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use list_pins::{PinLists, Pins};
use tools::writing::translated_texts::{date_and_time, signed, text, text_with};

/// How long one waits before it is said to be forgotten.
pub const STALE_DAYS: i64 = 7;

/// What the member may do of every suggestion.
pub struct Reader<'a> {
    pub guild_id: &'a str,
    pub zone: Tz,
    pub settles: bool,
    pub deletes: bool,
    pub sees_voters: bool,
    pub files: MemberFiles<'a>,
    pub lists: Option<PinLists>,
}

#[derive(Serialize)]
pub struct Card {
    id: String,
    author: ShownMember,
    date: String,
    has_enough_votes: bool,
    is_stale: bool,
    is_pending: bool,
    status: String,
    tone: &'static str,
    category: Option<String>,
    title: Option<String>,
    content: String,
    response: Option<Response>,
    score: String,
    /// `up`, `down` or `flat`.
    trend: &'static str,
    upvotes: i64,
    downvotes: i64,
    message: Option<String>,
    thread: Option<String>,
    rewarded: Option<String>,
    history: String,
    history_label: String,
    /// What its votes are shown under; `None` when they aren't.
    voters_of: Option<String>,
    pins: Option<Pins>,
    /// The question to answer before it is deleted.
    deletion: Option<String>,
    /// What `decision.js` fills the dialog with.
    decision: Option<String>,
}

#[derive(Serialize)]
struct Response {
    by: String,
    text: String,
}

/// What `decision.js` reads.
#[derive(Serialize)]
struct ToDecide<'a> {
    id: &'a str,
    content: &'a str,
    status: Status,
    response: Option<&'a str>,
    author: &'a str,
    about: String,
}

impl Reader<'_> {
    pub fn card(&self, suggestion: Suggestion) -> Card {
        let author = suggestion.author().to_string();
        let is_pending = suggestion.status == Status::Pending;
        let score = suggestion.score();
        let age = Utc::now() - suggestion.created_at;
        let present = |text: Option<String>| text.filter(|text| !text.is_empty());
        let decision = self.settles.then(|| {
            let decided = ToDecide {
                id: &suggestion.id,
                content: &suggestion.content,
                status: suggestion.status,
                response: suggestion.response_text.as_deref(),
                author: &author,
                about: text_with(
                    "suggestions_decision_subtitle",
                    &[
                        ("name", &author),
                        ("up", &suggestion.upvotes.to_string()),
                        ("down", &suggestion.downvotes.to_string()),
                    ],
                ),
            };
            serde_json::to_string(&decided).unwrap_or_default()
        });
        let title = present(suggestion.title);
        Card {
            date: date_and_time(&suggestion.created_at, &self.zone),
            has_enough_votes: is_pending && suggestion.threshold_reached_at.is_some(),
            is_stale: is_pending && age >= TimeDelta::days(STALE_DAYS),
            is_pending,
            status: text(suggestion.status.label()),
            tone: suggestion.status.tone(),
            response: present(suggestion.response_text).map(|words| Response {
                by: match &suggestion.responded_by_name {
                    Some(name) => text_with("suggestions_response_by", &[("name", name)]),
                    None => text("suggestions_staff_response"),
                },
                text: words,
            }),
            score: signed(score),
            trend: match score {
                1.. => "up",
                0 => "flat",
                _ => "down",
            },
            upvotes: suggestion.upvotes,
            downvotes: suggestion.downvotes,
            rewarded: suggestion
                .rewarded
                .as_ref()
                .filter(|given| given.xp > 0 || given.coins > 0)
                .map(|given| {
                    text_with(
                        "suggestions_rewarded",
                        &[
                            ("xp", &given.xp.to_string()),
                            ("coins", &given.coins.to_string()),
                        ],
                    )
                }),
            history: address(self.guild_id, "/all", &[("member", &suggestion.user_id)]),
            history_label: text_with("suggestions_member_history", &[("name", &author)]),
            voters_of: self
                .sees_voters
                .then(|| title.as_ref().unwrap_or(&author).clone()),
            pins: self.lists.as_ref().map(|lists| {
                let id = runique::urlencoding::encode(&suggestion.id);
                let pins = address(self.guild_id, &format!("/items/{id}/pins"), &[]);
                lists.pins_sent(&suggestion.id, &pins, DEEDS)
            }),
            deletion: self.deletes.then(|| {
                format!(
                    "{}\n\n{}\n\n• {}\n• {}",
                    text("suggestions_delete_title"),
                    text_with("suggestions_delete_desc", &[("name", &author)]),
                    text("suggestions_delete_impact_discord"),
                    text("suggestions_delete_impact_irreversible"),
                )
            }),
            decision,
            category: present(suggestion.category),
            title,
            message: suggestion.message_url,
            thread: suggestion.thread_url,
            content: suggestion.content,
            author: self.files.show(
                &suggestion.user_id,
                Some(&author),
                suggestion.avatar_url.as_deref(),
            ),
            id: suggestion.id,
        }
    }
}

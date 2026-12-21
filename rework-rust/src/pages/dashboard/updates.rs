//! `/dashboard/{guild_id}/updates`: Kotbo's announcements, with their polls and
//! the feedback they ask for.
use chrono_tz::Tz;
use runique::{axum::extract::rejection::QueryRejection, prelude::*};

use super::{
    pickers::{self, Choice},
    shell,
    texts::{Texts, day, day_and_time, number, text, text_with, texts},
    visit::Visit,
};
use crate::common::response::Failure;

const TEMPLATE: &str = "pages/dashboard/updates.html";
const PATH: &str = "/updates";

const TEXTS: &[&str] = &[
    "home_no_data",
    "upd_channel_desc",
    "upd_channel_old_kept",
    "upd_channel_placeholder",
    "upd_channel_save",
    "upd_channel_title",
    "upd_empty_desc",
    "upd_empty_title",
    "upd_feedback_closed",
    "upd_feedback_placeholder",
    "upd_feedback_title",
    "upd_poll_closed",
    "upd_poll_title",
    "upd_poll_your_vote",
    "upd_subtitle",
    "upd_title",
    "ntf_empty_title",
];

#[derive(Deserialize, Default)]
pub struct Asked {
    /// The update a notification links to.
    id: Option<String>,
}

/// `/api/dashboard/updates`, as the bot answers it.
#[derive(Deserialize)]
struct Answer {
    updates: Vec<Entry>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Entry {
    id: String,
    title: String,
    message: String,
    color: Option<String>,
    thumbnail_url: Option<String>,
    image_url: Option<String>,
    footer_text: Option<String>,
    poll_closes_at: Option<DateTime<Utc>>,
    feedback_label: Option<String>,
    poll_results: Option<PollResults>,
    my_vote: Option<usize>,
    my_feedback_count: i64,
    created_at: DateTime<Utc>,
    finished_at: Option<DateTime<Utc>>,
}

#[derive(Deserialize)]
struct PollResults {
    options: Vec<PollOption>,
    total: i64,
}

#[derive(Deserialize)]
struct PollOption {
    label: String,
    votes: i64,
}

/// `/patch-notes`: where the server receives the announcements.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PatchNotes {
    channel_id: Option<String>,
}

/// What `pages/dashboard/updates.html` shows.
#[derive(Serialize)]
struct UpdatesPage {
    /// For who manages the settings.
    channel: Option<ChannelChoice>,
    /// `None` when the bot doesn't answer.
    updates: Option<Vec<Update>>,
    text: Texts,
}

#[derive(Serialize)]
struct ChannelChoice {
    picked: String,
    options: Vec<Choice>,
}

#[derive(Serialize)]
struct Update {
    id: String,
    title: String,
    /// Markdown.
    message: String,
    color: String,
    thumbnail_url: Option<String>,
    image_url: Option<String>,
    footer: Option<String>,
    date: String,
    is_closed: bool,
    is_asked: bool,
    poll: Option<Poll>,
    feedback: Option<Feedback>,
}

#[derive(Serialize)]
struct Poll {
    votes: String,
    closes_at: Option<String>,
    options: Vec<Answerable>,
}

#[derive(Serialize)]
struct Answerable {
    label: String,
    votes: String,
    percent: i64,
    is_mine: bool,
}

#[derive(Serialize)]
struct Feedback {
    button: String,
    sent: Option<String>,
}

pub async fn updates(
    Extension(engine): Extension<AEngine>,
    asked: Result<Query<Asked>, QueryRejection>,
    visit: Visit,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    let (shell, answer, zone, channel) = tokio::join!(
        shell::load(&engine, &visit.member, PATH),
        visit.ask_bot_at::<Answer>("/api/dashboard/updates"),
        visit.timezone(&engine),
        ChannelChoice::read(&visit),
    );
    let (Some((shell, _)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let page = UpdatesPage {
        channel,
        updates: answer.map(|answer| {
            answer
                .updates
                .into_iter()
                .map(|entry| {
                    let is_asked = asked.id.as_deref() == Some(entry.id.as_str());
                    Update::of(entry, is_asked, &zone)
                })
                .collect()
        }),
        text: texts(TEXTS),
    };
    Ok(visit.show(TEMPLATE, &shell, "updates", &page).await)
}

impl ChannelChoice {
    /// `None` for who can't change it, or when it can't be read: saving a
    /// choice shown wrong would erase the right one.
    async fn read(visit: &Visit) -> Option<Self> {
        if !visit.member.access.can_manage_settings() {
            return None;
        }
        let (saved, options) = tokio::join!(
            visit.ask_bot::<PatchNotes>("/patch-notes"),
            pickers::writable_channels(visit),
        );
        let saved = saved?.channel_id;
        Some(Self {
            options: pickers::keeping(options?, &[&saved], &text("bdy_channel_gone")),
            picked: saved.unwrap_or_default(),
        })
    }
}

impl Update {
    fn of(entry: Entry, is_asked: bool, zone: &Tz) -> Self {
        let is_closed = entry.poll_closes_at.is_some_and(|at| at <= Utc::now());
        let my_vote = entry.my_vote;
        let closes_at = entry.poll_closes_at.filter(|_| !is_closed);
        Self {
            color: entry
                .color
                .filter(|color| is_hex_color(color))
                .unwrap_or_else(|| "#5865F2".to_string()),
            date: day(
                entry.finished_at.as_ref().unwrap_or(&entry.created_at),
                zone,
            ),
            is_closed,
            is_asked,
            poll: entry
                .poll_results
                .filter(|results| !results.options.is_empty())
                .map(|results| Poll {
                    votes: text_with("upd_poll_votes", &[("count", &number(results.total))]),
                    closes_at: closes_at.map(|at| {
                        text_with("upd_poll_closes_at", &[("date", &day_and_time(&at, zone))])
                    }),
                    options: results
                        .options
                        .into_iter()
                        .enumerate()
                        .map(|(index, option)| Answerable {
                            votes: number(option.votes),
                            percent: percent(option.votes, results.total),
                            is_mine: my_vote == Some(index),
                            label: option.label,
                        })
                        .collect(),
                }),
            feedback: entry.feedback_label.map(|button| Feedback {
                button,
                sent: (entry.my_feedback_count > 0).then(|| {
                    text_with(
                        "upd_feedback_count",
                        &[("count", &number(entry.my_feedback_count))],
                    )
                }),
            }),
            id: entry.id,
            title: entry.title,
            message: entry.message,
            thumbnail_url: entry.thumbnail_url,
            image_url: entry.image_url,
            footer: entry.footer_text,
        }
    }
}

fn percent(part: i64, total: i64) -> i64 {
    if total <= 0 {
        return 0;
    }
    (part as f64 / total as f64 * 100.0).round() as i64
}

fn is_hex_color(color: &str) -> bool {
    color.strip_prefix('#').is_some_and(|digits| {
        matches!(digits.len(), 3 | 6) && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
    })
}

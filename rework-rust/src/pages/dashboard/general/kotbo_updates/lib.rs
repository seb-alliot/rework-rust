//! `/dashboard/{guild_id}/updates`: Kotbo's announcements, with their polls and
//! the feedback they ask for.
mod routes;
pub mod writes;

pub use routes::routes;
use runique::chrono_tz::Tz;
use runique::{
    axum::extract::rejection::QueryRejection, http::request::Request as Page, prelude::*,
};

use base_discord::server_content::emojis::Emojis;
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::{
        member_visit::{Visit, render_page},
        server_choices,
    },
};
use guild_update_channel as update_channel;
use kotbo_updates::{self as announcements, Update as Announcement};
use tools::{
    forms::{
        form_choices::{self, Choice},
        htmx_forms::is_from_htmx,
    },
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, day, day_and_time, number, text, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/general/kotbo_updates.html";
/// What its forms change, for htmx.
const PART: &str = "pages/dashboard/general/_kotbo_updates_content.html";
const PATH: &str = "/updates";

const TEXTS: &[&str] = &[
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

/// What `pages/dashboard/general/kotbo_updates.html` shows.
#[derive(Serialize)]
struct UpdatesPage {
    /// For who manages the settings.
    channel: Option<ChannelChoice>,
    updates: Vec<Update>,
    /// Where the forms are sent.
    here: String,
    text: &'static Texts,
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
    /// Shown first, when the page opens on it.
    takes_focus: bool,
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
    request: Page,
) -> Result<Response, Failure> {
    let Query(asked) = asked.unwrap_or_default();
    show(&engine, &visit, request, &asked).await
}

async fn show(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    asked: &Asked,
) -> Result<Response, Failure> {
    let (shell, latest, zone, channel) = tokio::join!(
        page_frame::load_asked(engine, &visit.member, PATH, &request.headers),
        announcements::latest(&engine.db, &visit.member.session.user_id),
        visit.timezone(engine),
        ChannelChoice::read(engine, visit),
    );
    let (Some((shell, _)), zone) = (shell?, zone?) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let is_part = is_from_htmx(&request.headers);
    let emojis = Emojis::plain();
    let page = UpdatesPage {
        channel: channel?,
        updates: latest?
            .into_iter()
            .map(|update| {
                let is_asked = asked.id.as_deref() == Some(update.id.as_str());
                Update {
                    takes_focus: is_asked && !is_part,
                    ..Update::of(update, is_asked, &emojis, &zone)
                }
            })
            .collect(),
        here: link_to(visit.guild_id(), PATH),
        text: kept_texts(TEXTS),
    };
    let template = if shell.is_some() { TEMPLATE } else { PART };
    Ok(render_page(
        request,
        template,
        shell.as_ref(),
        "updates",
        &page,
    ))
}

impl ChannelChoice {
    /// `None` for who can't change it, or when the channels can't be read.
    async fn read(engine: &AEngine, visit: &Visit) -> Result<Option<Self>, DbErr> {
        if !visit.member.access.can_manage_settings() {
            return Ok(None);
        }
        let (saved, options) = tokio::join!(
            update_channel::chosen(&engine.db, visit.guild_id()),
            server_choices::writable_channels(visit),
        );
        let saved = saved?;
        Ok(options.map(|options| Self {
            options: form_choices::with_missing_choices(
                options,
                &[&saved],
                &text("bdy_channel_gone"),
            ),
            picked: saved.unwrap_or_default(),
        }))
    }
}

impl Update {
    fn of(update: Announcement, is_asked: bool, emojis: &Emojis, zone: &Tz) -> Self {
        let closes_at = update.closes_at.map(|at| at.and_utc());
        let is_closed = closes_at.is_some_and(|at| at <= Utc::now());
        let published_at = update.finished_at.unwrap_or(update.created_at).and_utc();
        let my_vote = update.my_vote.and_then(|index| usize::try_from(index).ok());
        let poll = update.poll.map(|poll| {
            let total = poll.total();
            Poll {
                votes: text_with("upd_poll_votes", &[("count", &number(total))]),
                closes_at: closes_at.filter(|_| !is_closed).map(|at| {
                    text_with("upd_poll_closes_at", &[("date", &day_and_time(&at, zone))])
                }),
                options: poll
                    .options
                    .into_iter()
                    .enumerate()
                    .map(|(index, (label, votes))| Answerable {
                        label,
                        votes: number(votes),
                        percent: percent(votes, total),
                        is_mine: my_vote == Some(index),
                    })
                    .collect(),
            }
        });
        let my_feedbacks = update.my_feedbacks;
        let feedback = update
            .feedback_label
            .filter(|label| !label.is_empty())
            .map(|button| Feedback {
                button,
                sent: (my_feedbacks > 0)
                    .then(|| text_with("upd_feedback_count", &[("count", &number(my_feedbacks))])),
            });
        Self {
            id: update.id,
            title: emojis.draw_plain(&update.title),
            message: emojis.draw_plain(&update.message),
            color: if is_hex_color(&update.color) {
                update.color
            } else {
                "#5865F2".to_string()
            },
            thumbnail_url: update.thumbnail_url,
            image_url: update.image_url,
            footer: update.footer.map(|footer| emojis.draw_plain(&footer)),
            date: day(&published_at, zone),
            is_closed,
            is_asked,
            takes_focus: false,
            poll,
            feedback,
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

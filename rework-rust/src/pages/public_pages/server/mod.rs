//! `/{guild_id}/…`: what a server opens to anyone about its life: its
//! rankings, its clans, its giveaways, its lotteries, its tournaments, its
//! quizzes and its news. A server with a site of its own that shows the same
//! thing sends its visitors there.
pub mod bracket;
pub mod clans;
pub mod events;
pub mod giveaways;
pub mod leveling;
pub mod lotteries;
pub mod news;
pub mod prestige;

use chrono_tz::Tz;
use runique::{
    axum::{extract::Request, response::Redirect},
    prelude::*,
};

use super::rendered;
use base::common::web::response::Failure;
use frontend::{is_preview_crawler, serve_link_preview};
use guild_community_site::old_addresses;
use pages_core::dashboard::shared::{
    answers::route_answers::{query_in, read_answer},
    people::initial_avatars::{color_of, initial_of, own_avatar},
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{Texts, texts},
    },
};

/// The dates are written there until the browser writes them where it is.
const ZONE: Tz = Tz::Europe__Paris;
const USUAL_SERVER_NAME: &str = "Kotbo Server";
/// What the frame of these pages says.
const FRAME_TEXTS: &[&str] = &[
    "leveling_public_footer_dashboard",
    "leveling_public_footer_powered_by",
    "leveling_public_footer_synced",
    "leveling_public_live_badge",
    "navbar_change_theme",
    "pub_shell_language",
];

#[derive(Deserialize)]
pub struct GuildInPath {
    guild_id: String,
}

/// The server a page is about, named by what the page read.
#[derive(Serialize)]
struct Server {
    id: String,
    /// Empty when nothing said it: the frame then finds it.
    name: String,
    icon: Option<String>,
}

impl Server {
    fn of(id: String, name: Option<String>, icon: Option<String>) -> Self {
        Self {
            id,
            name: name
                .filter(|name| name != USUAL_SERVER_NAME)
                .unwrap_or_default(),
            icon,
        }
    }

    /// For a sentence.
    fn said(&self) -> &str {
        if self.name.is_empty() {
            USUAL_SERVER_NAME
        } else {
            &self.name
        }
    }
}

/// What a page says when it has nothing to show: `components/public/state.html`.
#[derive(Serialize)]
struct Notice {
    icon: &'static str,
    title: String,
    text: String,
    /// Something went wrong.
    is_failure: bool,
}

impl Notice {
    fn new(icon: &'static str, title: String, text: String) -> Self {
        Self {
            icon,
            title,
            text,
            is_failure: false,
        }
    }

    fn failure(title: String, why: String) -> Self {
        Self {
            is_failure: true,
            ..Self::new("alert-triangle", title, why)
        }
    }
}

/// A member, as `components/public/face.html` draws them.
#[derive(Clone, Serialize)]
struct Face {
    name: String,
    avatar: Option<String>,
    initial: String,
    color: &'static str,
}

impl Face {
    fn of(id: &str, name: &str, avatar: Option<&str>) -> Self {
        Self {
            name: name.to_string(),
            avatar: own_avatar(avatar),
            initial: initial_of(name),
            color: color_of(id),
        }
    }
}

/// What comes before each of these pages: 404 for what isn't a server's id, the
/// preview for who draws one, and the page of the server's site which replaced
/// this one, known there as `old_as`. The error is what to answer instead.
async fn open_public_page(
    engine: &AEngine,
    guild_id: &str,
    old_as: Option<&str>,
    request: Request,
) -> Result<Request, Response> {
    if !is_server_id(guild_id) {
        return Err(StatusCode::NOT_FOUND.into_response());
    }
    if is_preview_crawler(request.headers()) {
        return Err(serve_link_preview(request).await);
    }
    if let Some(kind) = old_as
        && let Some(path) = path_on_site(engine, guild_id, kind).await
    {
        return Err(Redirect::temporary(&path).into_response());
    }
    Ok(request)
}

/// 17 to 19 digits: these addresses have nothing else to tell them from a page
/// of Kotbo's.
fn is_server_id(id: &str) -> bool {
    (17..=19).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit())
}

async fn path_on_site(engine: &AEngine, guild_id: &str, kind: &str) -> Option<String> {
    #[derive(Deserialize)]
    struct Answer {
        path: Option<String>,
    }

    let engine = engine.clone();
    let answer: Answer = read_answer(async {
        let asked = query_in(&format!("/?guildId={guild_id}&kind={kind}"))?;
        Ok::<_, Failure>(old_addresses::read(Extension(engine), asked).await)
    })
    .await?;
    answer.path
}

fn texts_with_frame(names: &[&'static str]) -> Texts {
    let mut said = texts(names);
    said.extend(texts(FRAME_TEXTS));
    said
}

/// `21 déc. 2026 18:30`.
fn moment(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::DayAndTime, &ZONE)
}

/// `color` when it is `#rrggbb`: it goes in a style.
fn safe_color(color: &str) -> Option<&str> {
    let digits = color.strip_prefix('#')?;
    (digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())).then_some(color)
}

/// `1.2M`, `3.4k`, or the whole number.
fn short_number(value: i64, whole: impl Fn(i64) -> String) -> String {
    match value {
        1_000_000.. => format!("{:.1}M", value as f64 / 1_000_000.0),
        1_000.. => format!("{:.1}k", value as f64 / 1_000.0),
        _ => whole(value),
    }
}

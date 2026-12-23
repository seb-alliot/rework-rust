//! `/profile/{user_id}`: what a member shows of themselves to anyone: their
//! figures, their roles and the events they took part in. Who has a dashboard
//! reads the member's file there instead, and `/profile/{tab}` is the member's
//! own profile: both are still the Svelte dashboard's.
mod texts;

use runique::{
    axum::extract::{FromRequest, Request},
    http::request::Request as Page,
    prelude::*,
};

use crate::{
    auth::signed_in::SignedIn,
    bot::relay::read_from_bot,
    common::format::is_discord_id,
    frontend::{is_preview_crawler, serve_browser_request, serve_link_preview},
    pages::dashboard::shared::{
        boost_badges::BoostBadge,
        translated_texts::{Texts, number, text, text_with, texts},
    },
    user::views::Reachable,
};

const TEMPLATE: &str = "pages/public_profile.html";
const MINUTES_PER_DAY: i64 = 1440;
/// After a month, the date is clearer than how long ago.
const DAYS_TOLD_AGO: i64 = 30;

#[derive(Deserialize)]
pub struct InPath {
    user_id: String,
}

/// `/api/public/profile/{id}`; what a private profile hides is null.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Profile {
    username: Option<String>,
    display_name: Option<String>,
    avatar: Option<String>,
    banner: Option<String>,
    bio: Option<String>,
    #[serde(default)]
    is_private: bool,
    #[serde(default)]
    roles: Vec<Role>,
    account_created_at: Option<DateTime<Utc>>,
    guild_joined_at: Option<DateTime<Utc>>,
    last_seen_at: Option<DateTime<Utc>>,
    message_count: Option<i64>,
    voice_time_seconds: Option<f64>,
    #[serde(default)]
    event_participations: Vec<Participation>,
    boosting_since: Option<DateTime<Utc>>,
    boost: Option<Boost>,
}

#[derive(Deserialize)]
struct Role {
    name: String,
}

#[derive(Deserialize)]
struct Participation {
    #[serde(default)]
    title: String,
    #[serde(rename = "type", default)]
    kind: String,
    date: Option<DateTime<Utc>>,
    #[serde(default)]
    score: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Boost {
    boosting_since: Option<DateTime<Utc>>,
    total_days: Option<i64>,
}

/// What `pages/public_profile.html` shows.
#[derive(Serialize)]
struct ProfilePage {
    /// Why there is no profile to show.
    refusal: Option<String>,
    profile: Option<Shown>,
    /// Where a visitor signs in, to come back here.
    sign_in: Option<String>,
    text: Texts,
}

#[derive(Serialize)]
struct Shown {
    name: String,
    username: String,
    initial: String,
    avatar: Option<String>,
    banner: Option<String>,
    badge: Option<BoostBadge>,
    is_private: bool,
    is_own: bool,
    stats: Vec<Stat>,
    bio: String,
    file: Vec<Line>,
    roles: Vec<String>,
    events: Vec<Event>,
}

#[derive(Serialize)]
struct Stat {
    label: String,
    value: String,
}

/// A line of the file: a date the browser writes where it is, with a text
/// after it, or a text alone.
#[derive(Serialize)]
struct Line {
    icon: &'static str,
    label: String,
    date: Option<Day>,
    value: String,
}

#[derive(Serialize)]
struct Day {
    /// The instant, in ISO.
    at: String,
    /// `2026-12-05`, shown until the script writes it.
    plain: String,
    /// `long`: `05 décembre 2026`; `short`: `5 déc. 2026`.
    form: &'static str,
}

#[derive(Serialize)]
struct Event {
    title: String,
    kind: String,
    date: Option<Day>,
    points: String,
}

fn long_day(date: &DateTime<Utc>) -> Day {
    Day {
        at: date.to_rfc3339(),
        plain: date.format("%Y-%m-%d").to_string(),
        form: "long",
    }
}

pub async fn public_profile(
    Extension(engine): Extension<AEngine>,
    Path(InPath { user_id }): Path<InPath>,
    member: Result<SignedIn, Response>,
    request: Request,
) -> Response {
    if !is_discord_id(&user_id) {
        return serve_browser_request(request).await;
    }
    if is_preview_crawler(request.headers()) {
        return serve_link_preview(request).await;
    }
    let session = member.ok().map(|SignedIn(session)| session);
    if let Some(session) = &session {
        // Without the list of their servers, they are shown what anyone sees.
        let has_dashboard = match Reachable::ask(&engine.db, session, false).await {
            Ok(reachable) => {
                let guilds = reachable.open_guilds(&engine.db, session).await;
                guilds.is_ok_and(|guilds| !guilds.is_empty())
            }
            Err(_) => false,
        };
        if has_dashboard {
            return serve_browser_request(request).await;
        }
    }

    let (parts, body) = request.into_parts();
    let answer = read_from_bot::<Profile>(&parts, &format!("/api/public/profile/{user_id}")).await;
    let is_own = session
        .as_ref()
        .is_some_and(|session| session.user_id == user_id);
    let shown = ProfilePage {
        refusal: answer.as_ref().err().map(|status| {
            let reason = text(if *status == StatusCode::NOT_FOUND {
                "ppf_err_not_found"
            } else {
                "ppf_err_fetch"
            });
            text_with("ppf_error_desc", &[("error", &reason)])
        }),
        profile: answer.ok().map(|profile| Shown::of(profile, is_own)),
        sign_in: session.is_none().then(|| {
            let back = format!("/profile/{user_id}");
            format!(
                "/api/auth/discord/login?returnTo={}",
                urlencoding::encode(&back)
            )
        }),
        text: texts(texts::TEXTS),
    };

    let mut page = match Page::from_request(Request::from_parts(parts, body), &()).await {
        Ok(page) => page,
        Err(refused) => return refused,
    };
    page.context.insert("public", &shown);
    match page.render(TEMPLATE) {
        Ok(response) => response,
        Err(failure) => failure.into_response(),
    }
}

impl Shown {
    fn of(profile: Profile, is_own: bool) -> Self {
        let filled = |text: &Option<String>| text.clone().filter(|text| !text.trim().is_empty());
        let username = profile.username.clone().unwrap_or_default();
        let name = filled(&profile.display_name)
            .or_else(|| filled(&profile.username))
            .unwrap_or_default();
        let minutes = (profile.voice_time_seconds.unwrap_or(0.0) / 60.0).round() as i64;
        let stat = |label: &str, value: String| Stat {
            label: text(label),
            value,
        };
        let stats = vec![
            stat("ppf_messages", number(profile.message_count.unwrap_or(0))),
            stat(
                "ppf_voice",
                text_with("ppf_minutes", &[("count", &minutes.to_string())]),
            ),
            stat("ppf_events", profile.event_participations.len().to_string()),
            stat(
                "ppf_tenure",
                profile
                    .guild_joined_at
                    .as_ref()
                    .map_or_else(|| text("ppf_unknown"), tenure),
            ),
        ];
        Self {
            initial: name
                .chars()
                .next()
                .map(|first| first.to_uppercase().to_string())
                .unwrap_or_default(),
            // The page's policy refuses the images of anyone but Discord.
            avatar: filled(&profile.avatar).filter(|url| is_shown_avatar(url)),
            banner: filled(&profile.banner).filter(|url| url.starts_with("https://")),
            badge: profile.boosting_since.map(BoostBadge::since),
            is_private: profile.is_private,
            is_own,
            stats,
            bio: filled(&profile.bio)
                .map_or_else(|| text("ppf_no_bio"), |bio| bio.trim().to_string()),
            file: file_of(&profile),
            roles: profile.roles.into_iter().map(|role| role.name).collect(),
            events: profile
                .event_participations
                .iter()
                .map(|event| Event {
                    title: event.title.clone(),
                    kind: event.kind.clone(),
                    date: event.date.as_ref().map(long_day),
                    points: text_with("ppf_points", &[("count", &event.score.to_string())]),
                })
                .collect(),
            name,
            username,
        }
    }
}

/// Discord's own avatar for who has none is the same for everybody: the
/// initial is shown instead.
fn is_shown_avatar(url: &str) -> bool {
    url.starts_with("https://") && !url.contains("/embed/avatars/")
}

fn file_of(profile: &Profile) -> Vec<Line> {
    let dated = |icon, label: &str, date: Option<&DateTime<Utc>>| Line {
        icon,
        label: text(label),
        date: date.map(long_day),
        value: if date.is_some() {
            String::new()
        } else {
            "-".to_string()
        },
    };
    let mut lines = Vec::new();
    let boost = profile.boost.as_ref();
    if let Some(since) = boost.and_then(|boost| boost.boosting_since.as_ref()) {
        let months = text_with("ppf_boost_value", &[("months", &months_since(since))]);
        lines.push(Line {
            icon: "zap",
            label: text("ppf_boost_title"),
            date: Some(long_day(since)),
            value: format!(" · {months}"),
        });
    }
    if let Some(days) = boost
        .and_then(|boost| boost.total_days)
        .filter(|days| *days != 0)
    {
        lines.push(Line {
            icon: "zap",
            label: text("mcm_boost_total"),
            date: None,
            value: text_with("boost_days", &[("count", &days.to_string())]),
        });
    }
    lines.push(dated(
        "user",
        "ppf_account_created",
        profile.account_created_at.as_ref(),
    ));
    lines.push(dated(
        "calendar",
        "ppf_joined",
        profile.guild_joined_at.as_ref(),
    ));
    lines.push(match &profile.last_seen_at {
        None => Line {
            icon: "clock",
            label: text("ppf_last_message"),
            date: None,
            value: text("ppf_never"),
        },
        Some(seen) => {
            let (date, value) = last_seen(seen);
            Line {
                icon: "clock",
                label: text("ppf_last_message"),
                date,
                value,
            }
        }
    });
    lines
}

/// As `boostMonths` of `packages/contracts/src/types/boosts.ts`.
fn months_since(since: &DateTime<Utc>) -> String {
    use chrono::Datelike;
    let now = Utc::now();
    let months = (now.year() - since.year()) * 12 + now.month() as i32 - since.month() as i32;
    (months - i32::from(now.day() < since.day()))
        .max(0)
        .to_string()
}

/// `8 mois`, `1 an(s)`: how long they have been on the server.
fn tenure(joined: &DateTime<Utc>) -> String {
    let days = (Utc::now() - *joined).num_days().max(0);
    let (name, count) = if days < 31 {
        ("sx_tenure_days", days)
    } else if days < 365 {
        ("sx_tenure_months", (days as f64 / 30.4).floor() as i64)
    } else {
        ("sx_tenure_years", days / 365)
    };
    text_with(name, &[("n", &count.to_string())])
}

/// `il y a 3 j`, then the date after a month.
fn last_seen(seen: &DateTime<Utc>) -> (Option<Day>, String) {
    let elapsed = (Utc::now() - *seen).num_seconds() as f64 / 60.0;
    let minutes = (elapsed.abs().round() as i64).max(1);
    if minutes >= MINUTES_PER_DAY * DAYS_TOLD_AGO {
        let day = Day {
            form: "short",
            ..long_day(seen)
        };
        return (Some(day), String::new());
    }
    let (name, count) = if minutes < 60 {
        ("sx_unit_min", minutes)
    } else if minutes < MINUTES_PER_DAY {
        ("sx_unit_hour", (minutes as f64 / 60.0).round() as i64)
    } else {
        (
            "sx_unit_day",
            (minutes as f64 / MINUTES_PER_DAY as f64).round() as i64,
        )
    };
    let unit = text_with(name, &[("n", &count.to_string())]);
    let told = if elapsed < 0.0 { "sx_in" } else { "sx_ago" };
    (None, text_with(told, &[("d", &unit)]))
}

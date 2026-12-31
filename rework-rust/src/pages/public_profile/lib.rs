//! `/profile/{user_id}`: what a member shows of themselves to anyone: their
//! figures, their roles and the events they took part in. Who has a dashboard
//! reads the member's file there instead, and `/profile/{tab}` is the member's
//! own profile: both open in the server they opened last.
mod bot_answers;
mod page_content;
mod routes;
mod texts;

use runique::{
    axum::extract::{FromRequest, Request},
    http::request::Request as Page,
    prelude::*,
};

use base_auth::signed_in::SignedIn;
use base_writing::format::is_discord_id;
use bot_answers::Profile;
use dashboard_frame::last_server::of_last_server;
use frontend::link_preview;
use guild_core::user::{public_profile, views::Reachable};
use page_content::{Line, ProfilePage, Shown, last_seen, long_day, months_since};
use tools::{
    answers::route_answers::read_answer_or_why,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{text, text_with},
    },
};

pub use routes::routes;

const TEMPLATE: &str = "pages/public_profile.html";

const MINUTES_PER_DAY: i64 = 1440;

/// After a month, the date is clearer than how long ago.
const DAYS_TOLD_AGO: i64 = 30;

#[derive(Deserialize)]
pub struct InPath {
    user_id: String,
}

pub async fn public_profile(
    Extension(engine): Extension<AEngine>,
    Path(InPath { user_id }): Path<InPath>,
    member: Result<SignedIn, Response>,
    request: Request,
) -> Response {
    if !is_discord_id(&user_id) {
        return of_last_server(request).await;
    }
    let request = match link_preview(request).await {
        Ok(preview) => return preview,
        Err(request) => *request,
    };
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
            return of_last_server(request).await;
        }
    }

    let (parts, body) = request.into_parts();
    let viewer = session.as_ref().map(|session| session.user_id.as_str());
    let asked = public_profile::read_as(&engine, viewer, &user_id);
    let answer = read_answer_or_why::<Profile>(asked).await;
    let is_own = session
        .as_ref()
        .is_some_and(|session| session.user_id == user_id);
    let shown = ProfilePage {
        refusal: answer.as_ref().err().map(|refusal| {
            let reason = text(if refusal.status == StatusCode::NOT_FOUND {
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
                runique::urlencoding::encode(&back)
            )
        }),
        text: kept_texts(texts::TEXTS),
    };

    let mut page = match Page::from_request(Request::from_parts(parts, body), &()).await {
        Ok(page) => page,
        Err(refused) => return refused,
    };
    page.context.insert("public", &shown);
    dashboard_frame::track_errors(&mut page);
    match page.render(TEMPLATE) {
        Ok(response) => response,
        Err(failure) => failure.into_response(),
    }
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

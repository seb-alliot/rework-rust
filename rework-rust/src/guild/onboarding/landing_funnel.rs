//! `POST /api/public/funnel`: what Kotbo's website saw of a visitor before
//! the bot reached a server: a page opened, the prices shown, a click on
//! "Add the bot".
//!
//! Nobody is signed in. Only the first steps of the funnel may be told, each
//! field is cut, and an address may only tell so many. Neither the address
//! nor a cookie is kept: the measure needs no consent that way.
use runique::prelude::serde_json::{Map, Value};
use runique::{
    axum::{body::Bytes, http::HeaderMap},
    prelude::*,
    translation::t,
};

use base::common::{
    database::db::now,
    scheduling::background::run_in_background,
    web::{
        cors,
        limits::rate_limiter,
        request::VisitorIp,
        response::json_error,
        sent_values::{cut_text, length},
    },
};
use entities_measures::acquisition_event;

/// A visit tells three or four steps; a tab left open tells none.
static TOLD: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(30, 60));

const LONGEST_BODY: usize = 1_024;
const LONGEST_FIELD: usize = 64;
const LONGEST_PATH: usize = 200;

/// The steps a visitor may tell: those before the bot arrives. Anything
/// later, a payment for one, is only ever told by the bot.
const BEFORE_THE_BOT: [&str; 9] = [
    "site_visit",
    "pricing_viewed",
    "comparison_viewed",
    "faq_opened",
    "sales_clicked",
    "invite_clicked",
    "invite_redirected",
    "dashboard_servers_seen",
    "discord_authorize_opened",
];
const INVITE_CLICKED: &str = "invite_clicked";
/// Where a visit comes from, as the website sorts it: never a whole address.
const REFERRERS: [&str; 7] = [
    "google",
    "bing",
    "duckduckgo",
    "discord",
    "internal",
    "direct",
    "other",
];
const SOURCES: [&str; 6] = ["landing", "docs", "discord", "dashboard", "direct", "other"];
/// What a link preview or a prefetch says of itself.
const NOT_A_VISIT: [&str; 4] = ["purpose", "sec-purpose", "x-purpose", "x-moz"];

static ROBOT: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(concat!(
        r"(?i)discordbot|twitterbot|googlebot|bingbot|facebookexternalhit|slackbot",
        r"|linkedinbot|whatsapp|telegrambot|applebot|yandexbot|duckduckbot|baiduspider",
        r"|semrushbot|ahrefsbot|mj12bot|petalbot|bytespider|gptbot|claudebot|curl/|wget/",
        r"|python-requests|go-http-client|headlesschrome|lighthouse",
        r"|(?-u:\b)bot(?-u:\b)|crawler|spider",
    ))
    .expect("the pattern of the robots is valid")
});

/// `POST /api/public/funnel`. Always answers 204, even for what it ignores:
/// the website never reads the answer, and saying what was refused would
/// only help to look for a way in.
pub async fn record_visit_step(
    Extension(engine): Extension<AEngine>,
    visitor: VisitorIp,
    headers: HeaderMap,
    body: Bytes,
) -> Response {
    // Kotbo's website is another site: its page is told it may read the
    // answer. A page that may not call is refused before anything is counted.
    let caller = match cors::caller(&headers) {
        Ok(caller) => caller,
        Err(refusal) => return refusal,
    };
    if !TOLD.is_allowed(&visitor.key()) {
        let too_many = json_error(StatusCode::TOO_MANY_REQUESTS, &t("api.funnel_too_many"));
        return caller.may_read(too_many);
    }
    if let Some(event) = told_by(&headers, &body) {
        let db = engine.db.clone();
        // The answer doesn't wait for the database.
        run_in_background("étape du visiteur", async move { event.insert(&db).await });
    }
    caller.may_read(StatusCode::NO_CONTENT.into_response())
}

/// The step the request tells; `None` for a robot and for what isn't one of
/// the steps a visitor may tell.
fn told_by(headers: &HeaderMap, body: &[u8]) -> Option<acquisition_event::ActiveModel> {
    if is_robot(headers) {
        return None;
    }
    let body = String::from_utf8_lossy(body);
    if body.is_empty() || length(&body) > LONGEST_BODY {
        return None;
    }
    let sent: Map<String, Value> = serde_json::from_str(&body).ok()?;

    let step = field(sent.get("step"), LONGEST_FIELD)?;
    if !BEFORE_THE_BOT.contains(&step) {
        return None;
    }
    let mut metadata = Map::new();
    if let Some(referrer) = field(sent.get("referrer"), LONGEST_FIELD)
        && REFERRERS.contains(&referrer)
    {
        metadata.insert("referrer".to_string(), referrer.into());
    }
    if let Some(path) = field(sent.get("path"), LONGEST_PATH) {
        metadata.insert("path".to_string(), path.into());
    }
    let content = field(sent.get("content"), LONGEST_FIELD);
    let content = if step == INVITE_CLICKED {
        content.and_then(invite_button)
    } else {
        content.map(str::to_string)
    };

    Some(acquisition_event::ActiveModel {
        step: Set(step.to_string()),
        visitor_id: Set(field(sent.get("visitorId"), LONGEST_FIELD).map(str::to_string)),
        source: Set(Some(source(sent.get("source")).to_string())),
        campaign: Set(field(sent.get("campaign"), LONGEST_FIELD).map(str::to_string)),
        content: Set(content),
        metadata: Set((!metadata.is_empty()).then_some(Value::Object(metadata))),
        occurred_at: Set(now()),
        ..Default::default()
    })
}

/// A text really sent, without the spaces around it and cut to `longest`.
fn field(sent: Option<&Value>, longest: usize) -> Option<&str> {
    let text = sent?.as_str()?.trim();
    (!text.is_empty()).then(|| cut_text(text, longest))
}

/// Where the visitor was: a page of the website says `landing`, and so does
/// one that says nothing.
fn source(sent: Option<&Value>) -> &'static str {
    let said = match sent {
        None | Some(Value::Null) => return "landing",
        Some(said) => said.as_str().unwrap_or_default().trim().to_lowercase(),
    };
    if said.is_empty() {
        return "direct";
    }
    SOURCES
        .iter()
        .copied()
        .find(|known| *known == said)
        .unwrap_or("other")
}

/// The button clicked, under one name whatever the page: the last section's
/// button is the same as the others.
fn invite_button(content: &str) -> Option<String> {
    let lowered = content.to_lowercase();
    let button = cut_text(&lowered, LONGEST_FIELD);
    let button = match button.strip_suffix("-final") {
        Some(named) if button != "final" => named,
        _ => button,
    };
    (!button.is_empty()).then(|| button.to_string())
}

/// Whether the request comes from a robot, a link preview or a prefetch
/// rather than from someone's click. A browser always names itself.
fn is_robot(headers: &HeaderMap) -> bool {
    let said = |name: &str| {
        headers
            .get(name)
            .and_then(|value| value.to_str().ok())
            .unwrap_or_default()
    };
    let is_preview = NOT_A_VISIT.iter().any(|name| {
        let purpose = said(name).to_lowercase();
        purpose.contains("prefetch") || purpose.contains("preview")
    });
    let browser = said("user-agent").trim();
    is_preview || browser.is_empty() || ROBOT.is_match(browser)
}

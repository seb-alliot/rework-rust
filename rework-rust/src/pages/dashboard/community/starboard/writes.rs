//! What the page changes, all of it by the bot, which puts right the messages it
//! already posted on Discord.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, PATH, answer::Answer, settings, show};
use base::common::web::response::Failure;
use guild_starboard::{formulaires::BoardSettings, overview as guild_overview};
use pages_core::dashboard::{
    community::bot_deeds::ask_bot,
    shared::{
        answers::route_answers::read_answer,
        forms::{
            form_choices,
            htmx_forms::{check_action, is_from_htmx, refused, why_refused, with_failure_message},
        },
        page::{
            member_visit::{OwnVisit, Visit, render_page},
            opened_page::OpenedPage,
        },
        people::role_tiers::NewLine,
        writing::translated_texts::text,
    },
};

const TIER_LINE: &str = "pages/dashboard/community/_role_tier_line.html";
const THRESHOLD_LINE: &str = "pages/dashboard/community/_channel_threshold_line.html";
const SAVED: &str = "starboard_save_success";

/// `POST /starboard/rules`
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<BoardSettings>(BoardSettings::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = Value::Object(form.into_form().settings());
            ask_bot(&visit, Method::PATCH, PATH, &sent).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    answer(&engine, &visit, request, written, SAVED).await
}

/// `GET /starboard/roles/new`: one more tier, after those in the form.
pub async fn new_tier(Query(written): Query<StrMap>, _visit: OwnVisit, request: Page) -> Response {
    match NewLine::after(&written, settings::TIER_STEP, settings::TIER_TEXTS) {
        Some(line) => render_page(request, TIER_LINE, None, "added", &line),
        None => StatusCode::NO_CONTENT.into_response(),
    }
}

/// `GET /starboard/thresholds/new?new_threshold_channel=&threshold=`: a channel with a
/// threshold of its own, which starts from the one of the others.
pub async fn new_threshold(
    Query(written): Query<StrMap>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Response {
    let written = |name: &str| written.get(name).map(|value| value.trim());
    let channels = form_choices::writable_channels(&visit).await;
    let picked = written("new_threshold_channel").unwrap_or_default();
    let mut known = channels.iter().flatten();
    let Some(channel) = known.find(|channel| channel.id == picked) else {
        return StatusCode::NO_CONTENT.into_response();
    };
    let threshold = written("threshold").and_then(|value| value.parse().ok());
    let line = settings::NewThreshold::of(channel, threshold);
    render_page(request, THRESHOLD_LINE, None, "added", &line)
}

/// `POST /starboard/excluded/{user_id}`: the messages of a member never get there.
pub async fn exclude_author(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let author = request.get_path("user_id").unwrap_or_default().to_string();
    let read = guild_overview::read(visit.engine(), visit.member.clone());
    let written = match read_answer::<Answer>(read).await {
        Some(Answer { config, .. }) => {
            let mut excluded = config.blocked_user_ids;
            if !excluded.contains(&author) {
                excluded.push(author);
            }
            let sent = json!({ "blockedUserIds": excluded });
            ask_bot(&visit, Method::PATCH, PATH, &sent).await
        }
        // Without the others, they would be let back in.
        None => Err(Failure::refused(
            StatusCode::BAD_GATEWAY,
            &text("starboard_load_error"),
        )),
    };
    answer(&engine, &visit, request, written, SAVED).await
}

/// `POST /starboard/entries/{entry_id}/{deed}`: `block` takes a message away for good,
/// `unblock` lets it back.
pub async fn change_entry(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (deed, said) = match request.get_path("deed") {
        Some("block") => ("block", "starboard_block_success"),
        Some("unblock") => ("unblock", "starboard_unblock_success"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let entry = urlencoding::encode(request.get_path("entry_id").unwrap_or_default()).into_owned();
    let path = format!("{PATH}/entries/{entry}/{deed}");
    let written = ask_bot(&visit, Method::POST, &path, &json!({})).await;
    answer(&engine, &visit, request, written, said).await
}

/// The tab the form was sent from, which says `said`; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    said: &str,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(visit, &request, PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    let said = text(said);
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let asked = opened.asked::<Asked>();
    let page = show(engine, visit, request, &opened.tab, asked).await?;
    Ok(with_failure_message(page, &said))
}

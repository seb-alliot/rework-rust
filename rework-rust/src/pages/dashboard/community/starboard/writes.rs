//! What the page changes. The rules are in `guild_starboard`.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{Asked, PATH, answer::Answer, settings, show};
use base_web::{
    request::{InAddress, JsonBody},
    response::Failure,
};
use dashboard_frame::{
    community::bot_deeds::done_by,
    visit::{
        member_visit::{OwnVisit, Visit, render_page},
        opened_page::OpenedPage,
        server_choices,
    },
};
use guild_core::access::Own;
use guild_starboard::{
    board::board_messages, configuration::changes, formulaires::BoardSettings,
    showing::overview as guild_overview,
};
use tools::{
    answers::route_answers::{path_of, read_answer},
    forms::htmx_forms::{check_action, is_from_htmx, refused, why_refused, with_failure_message},
    people::role_tiers::NewLine,
    writing::translated_texts::text,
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
            save(&visit, sent).await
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
    let channels = server_choices::writable_channels(&visit).await;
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
    let author = request.part("user_id").to_string();
    let read = guild_overview::read(visit.engine(), visit.member.clone());
    let written = match read_answer::<Answer>(read).await {
        Some(Answer { config, .. }) => {
            let mut excluded = config.blocked_user_ids;
            if !excluded.contains(&author) {
                excluded.push(author);
            }
            let sent = json!({ "blockedUserIds": excluded });
            save(&visit, sent).await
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
    let entry = request.part("entry_id");
    let named = path_of(json!({ "entry_id": entry, "deed": deed }))?;
    let member = Own(visit.member.clone());
    let changed = board_messages::change(visit.engine(), member, named);
    let written = done_by(changed).await.map(drop);
    answer(&engine, &visit, request, written, said).await
}

async fn save(visit: &Visit, sent: Value) -> Result<(), Failure> {
    let saved = changes::save(visit.engine(), visit.member.clone(), JsonBody(sent));
    done_by(saved).await.map(drop)
}

/// The tab the form was sent from, which says `said`; or why it was refused.
async fn answer(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<(), Failure>,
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

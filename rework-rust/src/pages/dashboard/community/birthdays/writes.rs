//! What the page changes. The settings are written here; the bot makes the role, and
//! posts on Discord the panel and the announcement that is tried.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    serde::de::IgnoredAny,
};

use super::{ExtraMessage, Mark, PATH, member_marks, show};
use base_web::response::Failure;
use dashboard_frame::{
    community::bot_deeds::{ask_bot, refused_by},
    visit::{
        member_visit::{OwnVisit, Visit, render_page},
        opened_page::OpenedPage,
    },
};
use guild_birthdays::{
    formulaires::{BirthdayPanel, BirthdaySettings, extra_message_field, free_field},
    settings_changes::{self, save_sent},
};
use tools::{
    answers::route_answers::read_answer_or_why,
    forms::htmx_forms::{check_token, is_from_htmx, refused, why_refused, with_failure_message},
    writing::translated_texts::{Texts, text, texts},
};

const MESSAGE_LINE: &str = "pages/dashboard/community/_birthday_message_line.html";

/// A message just added.
#[derive(Serialize)]
struct NewMessage {
    message: ExtraMessage,
    marks: Vec<Mark>,
    longest: usize,
    text: Texts,
}

/// `POST /birthdays/{tab}`: the settings of the tab.
pub async fn save(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let tab = request.get_path("tab").unwrap_or_default();
    let Some(form) = form_of(&request, tab) else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    // The bot takes the request of the member when the calendar leaves a channel where
    // it is posted.
    let to_bot = |sent: &Value| visit.request_with(Method::PATCH, "/birthdays/config", sent);
    let saved = save_sent(&engine, &visit.member, form, &request, to_bot);
    let written = read_answer_or_why::<IgnoredAny>(saved).await;
    let written = written.map(drop).map_err(refused_by);
    let said = "api_ok_update_birthday_config";
    answer(&engine, &visit, request, written, said).await
}

/// The settings of `tab` as they were sent; `None` when it has none.
fn form_of(request: &Page, tab: &str) -> Option<BirthdaySettings> {
    let nothing = StrMap::new();
    let sent = request.prisme.checked_data().unwrap_or(&nothing);
    let mut form = request.form::<BirthdaySettings>(BirthdaySettings::NAME);
    form.keep_tab(tab, sent).then_some(form)
}

/// `GET /birthdays/announcement/messages/new`: one more message, after those in the
/// form.
pub async fn new_message(
    Query(written): Query<StrMap>,
    _visit: OwnVisit,
    request: Page,
) -> Response {
    let Some(at) = free_field(&written) else {
        return StatusCode::NO_CONTENT.into_response();
    };
    let added = NewMessage {
        message: ExtraMessage {
            field: extra_message_field(at),
            value: String::new(),
        },
        marks: member_marks(),
        longest: BirthdaySettings::LONGEST_MESSAGE,
        text: texts(&["bdy_extra_label", "bdy_extra_remove"]),
    };
    render_page(request, MESSAGE_LINE, None, "added", &added)
}

/// `POST /birthdays/announcement/test`: the announcement as it is written, saved or
/// not, posted for the member who asks.
pub async fn try_announcement(visit: Visit, request: Page) -> Response {
    let written = tried(&visit, &request).await;
    leave_as_is(&visit, &request, written, "bdy_test_sent").await
}

async fn tried(visit: &Visit, request: &Page) -> Result<(), Failure> {
    let Some(form) = form_of(request, BirthdaySettings::ANNOUNCEMENT) else {
        return Err(missing("bdy_test_needs_channel"));
    };
    let form = match ValidationForm::try_form(form, request).await {
        Ok(form) => form,
        Err(form) => {
            // In the words of the page, as when it is saved.
            let why = settings_changes::why_refused(&form);
            let refusal = read_answer_or_why::<IgnoredAny>(async { why });
            return refusal.await.map(drop).map_err(refused_by);
        }
    };
    let sent = form.body();
    if sent["channelId"].is_null() {
        return Err(missing("bdy_test_needs_channel"));
    }
    ask_bot(visit, Method::POST, "/birthdays/test", &sent)
        .await
        .map(drop)
}

/// `POST /birthdays/members/panel`: where the members write their date.
pub async fn post_panel(visit: Visit, request: Page) -> Response {
    let form = request.form::<BirthdayPanel>(BirthdayPanel::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = form.into_form().body();
            if sent["channelId"].is_null() {
                Err(missing("bdy_channel_placeholder"))
            } else {
                ask_bot(&visit, Method::POST, "/birthdays/panel", &sent)
                    .await
                    .map(drop)
            }
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    leave_as_is(&visit, &request, written, "bdy_panel_posted").await
}

/// `POST /birthdays/rewards/role`: the bot makes the role of the day.
pub async fn create_role(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_token(&request)?;
    let written = ask_bot(&visit, Method::POST, "/birthdays/role", &json!({}))
        .await
        .map(drop);
    answer(&engine, &visit, request, written, "bdy_role_created").await
}

fn missing(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &text(why))
}

/// The page keeps what is written in it, and says `said`; or why it was refused.
async fn leave_as_is(
    visit: &Visit,
    request: &Page,
    written: Result<(), Failure>,
    said: &str,
) -> Response {
    let opened = OpenedPage::of(visit, request, PATH);
    match written {
        Err(failure) => refused(request, failure, &opened.address()).await,
        Ok(_) if is_from_htmx(&request.headers) => {
            with_failure_message(StatusCode::NO_CONTENT.into_response(), &text(said))
        }
        Ok(_) => opened.again(request, &text(said)).await,
    }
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
    let page = show(engine, visit, request, &opened.tab).await?;
    Ok(with_failure_message(page, &said))
}

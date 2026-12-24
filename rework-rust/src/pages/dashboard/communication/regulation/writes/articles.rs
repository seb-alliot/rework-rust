//! The articles of the rules, and their channel.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{answer, answer_to_field, change, save_setting};
use base::common::web::{request::JsonBody, response::Failure};
use formulaires::regulation::{ArticlesOrder, RegulationChannel};
use guild_core::access::Own;
use guild_moderation::{formulaires::RegulationArticle, regulation::article_changes};
use pages_core::dashboard::{
    communication::answers::{ask_bot, written_by},
    shared::{
        answers::route_answers::path_with,
        forms::htmx_forms::{check_action, is_from_htmx, why_refused, with_failure_message},
        page::member_visit::{OwnVisit, Visit},
        writing::translated_texts::text,
    },
};

/// `POST /regulation/publication/channel`
pub async fn choose_channel(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<RegulationChannel>(RegulationChannel::NAME);
    let sent = match ValidationForm::try_form(form, &request).await {
        Ok(form) => Ok(form.into_form().body()),
        Err(form) => Err(why_refused(form.forms())),
    };
    let said = match &sent {
        Ok(sent) if sent["regulationChannelId"].is_string() => "regulation_channel_updated",
        _ => "regulation_channel_removed",
    };
    let written = save_setting(&visit, sent).await;
    answer_to_field(&engine, &visit, request, written, said).await
}

/// `POST /regulation/publication/publish`: the bot posts the message of the rules, or
/// edits it, and checks who may ask for it.
pub async fn publish(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let was_published = request
        .prisme
        .checked_data()
        .is_some_and(|sent| sent.contains_key("again"));
    let written = match check_action(&request).await {
        Ok(()) => ask_bot(&visit, Method::POST, "/regulation/publish", &json!({})).await,
        Err(failure) => Err(failure),
    };
    let said = if was_published {
        "regulation_republished"
    } else {
        "regulation_published"
    };
    answer(&engine, &visit, request, written, said).await
}

/// `POST /regulation/articles/new`
pub async fn add_article(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match article_sent(&request).await {
        Ok(sent) => {
            let member = Own(visit.member.clone());
            written_by(article_changes::add(visit.engine(), member, JsonBody(sent))).await
        }
        Err(failure) => Err(failure),
    };
    answer(
        &engine,
        &visit,
        request,
        written,
        "regulation_article_added",
    )
    .await
}

/// `POST /regulation/articles/{article_id}`
pub async fn save_article(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match article_sent(&request).await {
        Ok(sent) => change(&visit, &request, sent).await,
        Err(failure) => Err(failure),
    };
    answer(
        &engine,
        &visit,
        request,
        written,
        "regulation_article_updated",
    )
    .await
}

/// `POST /regulation/articles/{article_id}/{deed}`: `show`, `hide` or `remove`.
pub async fn change_article(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let deed = request.get_path("deed").unwrap_or_default().to_string();
    let said = match deed.as_str() {
        "show" | "hide" => "regulation_article_visibility_updated",
        "remove" => "regulation_article_deleted",
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = match check_action(&request).await {
        Ok(()) if deed == "remove" => {
            let id = path_with("article_id", article_id(&request))?;
            let member = Own(visit.member.clone());
            written_by(article_changes::remove(visit.engine(), member, id)).await
        }
        Ok(()) => change(&visit, &request, json!({ "enabled": deed == "show" })).await,
        Err(failure) => Err(failure),
    };
    answer(&engine, &visit, request, written, said).await
}

/// `POST /regulation/articles/order`. The rows are already in their place: only a
/// refusal draws them again.
pub async fn order_articles(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<ArticlesOrder>(ArticlesOrder::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = JsonBody(form.into_form().body());
            let member = Own(visit.member.clone());
            written_by(article_changes::reorder(visit.engine(), member, sent)).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let said = "regulation_reorder_success";
    if written.is_ok() && is_from_htmx(&request.headers) {
        return Ok(with_failure_message(
            StatusCode::NO_CONTENT.into_response(),
            &text(said),
        ));
    }
    answer_to_field(&engine, &visit, request, written, said).await
}

async fn article_sent(request: &Page) -> Result<Value, Failure> {
    let form = request.form::<RegulationArticle>(RegulationArticle::NAME);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(form.into_form().body()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

pub(super) fn article_id(request: &Page) -> &str {
    request.get_path("article_id").unwrap_or_default()
}

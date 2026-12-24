//! What the page changes. The bot publishes the rules and the message of the identity
//! check; the rest is written here.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{PATH, identity_writes, show};
use crate::{
    common::{request::JsonBody, response::Failure},
    formulaires::{
        moderation::RegulationArticle,
        regulation::{AcceptanceRole, ArticlesOrder, CaptchaSettings, RegulationChannel},
    },
    guild::{
        access::Own, moderation::regulation::article_changes,
        raid_protection::settings as raid_protection, settings,
    },
    pages::dashboard::{
        communication::answers::{ask_bot, why, written_by},
        shared::{
            htmx_forms::{check_action, is_from_htmx, refused, saying, saying_failed, why_refused},
            member_visit::{OwnVisit, Visit},
            opened_page::OpenedPage,
            route_answers::path_with,
            translated_texts::text,
        },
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
        return Ok(saying(StatusCode::NO_CONTENT.into_response(), &text(said)));
    }
    answer_to_field(&engine, &visit, request, written, said).await
}

/// `POST /regulation/verification/captcha`
pub async fn save_captcha(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    raid_protection::check_write(&engine.db, &visit.member).await?;
    let form = request.form::<CaptchaSettings>(CaptchaSettings::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let sent = form.into_form().settings();
            raid_protection::change(&engine, &visit.member, sent).await
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = written.map(|_| Value::Null);
    answer(
        &engine,
        &visit,
        request,
        written,
        "regulation_captcha_saved",
    )
    .await
}

/// `POST /regulation/verification/identity`
pub async fn check_identity(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = identity_writes::save(&engine, &visit, &request, false).await;
    let written = written.map(|()| Value::Null);
    answer(&engine, &visit, request, written, "da_verif_updated").await
}

/// `POST /regulation/verification/identity/deploy`: nothing changes on the page.
pub async fn deploy_identity(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let opened = OpenedPage::of(&visit, &request, PATH);
    if let Err(failure) = identity_writes::deploy(&visit, &request).await {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    let said = text("da_embed_sent");
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    Ok(saying(StatusCode::NO_CONTENT.into_response(), &said))
}

/// `POST /regulation/verification/acceptance`: the role of those who accept the rules.
pub async fn choose_role(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<AcceptanceRole>(AcceptanceRole::NAME);
    let sent = match ValidationForm::try_form(form, &request).await {
        Ok(form) => Ok(form.into_form().body()),
        Err(form) => Err(why_refused(form.forms())),
    };
    let written = save_setting(&visit, sent).await;
    let said = "regulation_role_updated_toast";
    answer_to_field(&engine, &visit, request, written, said).await
}

/// `POST /regulation/verification/acceptance/{state}`: the rules are to accept (`on`,
/// `off`), the channels are hidden until then (`lock`, `unlock`).
pub async fn switch_acceptance(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let (name, is_on, said) = match request.get_path("state").unwrap_or_default() {
        "on" => (
            "regulationVerificationEnabled",
            true,
            "regulation_verif_enabled_toast",
        ),
        "off" => (
            "regulationVerificationEnabled",
            false,
            "regulation_verif_disabled_toast",
        ),
        "lock" => (
            "regulationLockEnabled",
            true,
            "regulation_lock_enabled_toast",
        ),
        "unlock" => (
            "regulationLockEnabled",
            false,
            "regulation_lock_disabled_toast",
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let sent = check_action(&request).await;
    let written = save_setting(&visit, sent.map(|()| json!({ name: is_on }))).await;
    answer(&engine, &visit, request, written, said).await
}

async fn article_sent(request: &Page) -> Result<Value, Failure> {
    let form = request.form::<RegulationArticle>(RegulationArticle::NAME);
    match ValidationForm::try_form(form, request).await {
        Ok(form) => Ok(form.into_form().body()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

fn article_id(request: &Page) -> &str {
    request.get_path("article_id").unwrap_or_default()
}

/// Writes what is `sent` in the article of the address.
async fn change(visit: &Visit, request: &Page, sent: Value) -> Result<Value, Failure> {
    let id = path_with("article_id", article_id(request))?;
    let member = Own(visit.member.clone());
    written_by(article_changes::change(
        visit.engine(),
        member,
        id,
        JsonBody(sent),
    ))
    .await
}

/// Writes one of the settings of the server.
async fn save_setting(visit: &Visit, sent: Result<Value, Failure>) -> Result<Value, Failure> {
    let sent = JsonBody(sent?);
    written_by(settings::write(visit.engine(), visit.member.clone(), sent)).await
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
    let page = show(engine, visit, request, &opened.tab).await?;
    Ok(saying(page, &said))
}

/// The same for what is written as soon as it is picked or moved: refused, the tab
/// shows again what is saved.
async fn answer_to_field(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    written: Result<Value, Failure>,
    said: &str,
) -> Result<Response, Failure> {
    match written {
        Err(failure) if is_from_htmx(&request.headers) => {
            let opened = OpenedPage::of(visit, &request, PATH);
            let why = why(failure).await;
            let page = show(engine, visit, request, &opened.tab).await?;
            Ok(saying_failed(page, &why))
        }
        written => answer(engine, visit, request, written, said).await,
    }
}

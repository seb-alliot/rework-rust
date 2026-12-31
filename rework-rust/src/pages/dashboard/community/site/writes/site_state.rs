//! The site itself: made, opened, closed, filled by itself.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    serde::de::IgnoredAny,
};

use super::{Then, accepted, answer, answer_alone, ask_site};
use crate::{Asked, Making, PATH, reasons, show};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::visit::member_visit::OwnVisit;
use guild_community_site::{
    SiteMember,
    formulaires::{AutomaticSite, NewSite, SiteSettings, StaffCard},
    team::staff_profile,
};
use tools::{
    answers::{refusal_texts::refused_saying, route_answers::read_answer_or_why},
    forms::htmx_forms::{check_action, is_from_htmx},
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// `POST /site/instant`: the site composed from the server. When it can't be, the
/// member makes it.
pub async fn compose(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let composed = ask_site(&visit, Method::POST, "/instant", &json!({})).await;
    let making = match composed {
        Ok(_) => Making::Composed,
        Err(_) => Making::ByHand,
    };
    if !is_from_htmx(&request.headers) {
        return Ok(Redirect::to(&link_to(visit.guild_id(), PATH)).into_response());
    }
    show(&engine, &visit, request, "", &Asked::default(), making).await
}

/// `POST /site/new`
pub async fn create(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<NewSite>(&request, NewSite::NAME).await {
        Ok(form) => ask_site(&visit, Method::POST, "", &form.body()).await,
        Err(failure) => Err(failure),
    };
    let said = text("ste_created_toast");
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/state/{deed}`: `online`, `offline`, `later` for the offer of the gallery,
/// or `delete`.
pub async fn change_state(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (method, body, said, then) = match request.get_path("deed") {
        Some("online") => (
            Method::PATCH,
            json!({ "published": true }),
            text("ste_site_online_toast"),
            Then::Same,
        ),
        Some("offline") => (
            Method::PATCH,
            json!({ "published": false }),
            text("ste_site_offline_toast"),
            Then::Same,
        ),
        Some("later") => (
            Method::PATCH,
            json!({ "settings": { "templatePromptDismissed": true } }),
            String::new(),
            Then::Same,
        ),
        Some("delete") => (
            Method::DELETE,
            json!({}),
            text("ste_site_deleted"),
            Then::First,
        ),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = ask_site(&visit, method, "", &body).await;
    answer(&engine, &visit, request, written, &said, then).await
}

/// `POST /site/profile`: the member's card on the team page.
pub async fn save_profile(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<StaffCard>(&request, StaffCard::NAME).await {
        Ok(form) => {
            let member = SiteMember::of(&engine.db, &visit.member).await?;
            let write = staff_profile::save_profile(visit.engine(), member, JsonBody(form.body()));
            let written = read_answer_or_why::<IgnoredAny>(write).await;
            written
                .map(|_| Value::Null)
                .map_err(|refusal| refused_saying(refusal, reasons::refusal_text))
        }
        Err(failure) => Err(failure),
    };
    let said = text("ste_profile_saved");
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/agent/{deed}`: `interrupt` or `allow`. The script of the banner then
/// reads what the agent does.
pub async fn change_agent(OwnVisit(visit): OwnVisit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let (path, said) = match request.get_path("deed") {
        Some("interrupt") => ("/agent/interrupt", "ste_agent_interrupted_toast"),
        Some("allow") => ("/agent/allow", "ste_agent_allowed_toast"),
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = ask_site(&visit, Method::POST, path, &json!({})).await;
    Ok(answer_alone(&visit, &request, written.map(|_| text(said))).await)
}

/// `POST /site/settings/save`
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<SiteSettings>(&request, SiteSettings::NAME).await {
        Ok(form) => ask_site(&visit, Method::PATCH, "", &form.body()).await,
        Err(failure) => Err(failure),
    };
    let said = text("ste_settings_saved");
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/auto/save`
pub async fn save_automatic(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let written = match accepted::<AutomaticSite>(&request, AutomaticSite::NAME).await {
        Ok(form) => ask_site(&visit, Method::PATCH, "", &form.body()).await,
        Err(failure) => Err(failure),
    };
    let said = text("ste_settings_saved");
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

/// `POST /site/auto/run/{deed}`: `weekly` publishes the summary of the week,
/// `module-pages` makes the pages of the modules that have none.
pub async fn run_automatic(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let path = match request.get_path("deed") {
        Some("weekly") => "/auto/weekly",
        Some("module-pages") => "/auto/module-pages",
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let written = ask_site(&visit, Method::POST, path, &json!({})).await;
    let created = written
        .as_ref()
        .ok()
        .and_then(|made| made["created"].as_i64());
    let said = match created {
        _ if path == "/auto/weekly" => text("ste_auto_weekly_done"),
        Some(created) if created > 0 => {
            text_with("ste_auto_modules_done", &[("count", &created.to_string())])
        }
        _ => text("ste_auto_modules_none"),
    };
    answer(&engine, &visit, request, written, &said, Then::Same).await
}

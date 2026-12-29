//! What the page changes, saved by the rules of `guild_confessions`.
use runique::{http::request::Request as Page, prelude::*, serde::de::IgnoredAny};

use super::{PATH, show};
use base_web::response::Failure;
use dashboard_frame::{
    community::bot_deeds::refused_by,
    visit::{member_visit::Visit, opened_page::OpenedPage},
};
use guild_confessions::{formulaires::ConfessionSettings, panel, settings_changes};
use tools::{
    answers::route_answers::read_answer_or_why,
    forms::htmx_forms::{check_token, is_from_htmx, refused, why_refused, with_failure_message},
    writing::translated_texts::text,
};

/// `POST /confessions/settings/save`
pub async fn save_settings(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let form = request.form::<ConfessionSettings>(ConfessionSettings::NAME);
    let written = match ValidationForm::try_form(form, &request).await {
        Ok(form) => {
            let saved = settings_changes::save(&engine, &visit.member, form);
            let saved = read_answer_or_why::<IgnoredAny>(saved).await;
            saved.map(drop).map_err(refused_by)
        }
        Err(form) => Err(why_refused(form.forms())),
    };
    let opened = OpenedPage::of(&visit, &request, PATH);
    if let Err(failure) = written {
        return Ok(refused(&request, failure, &opened.address()).await);
    }
    let said = text("cfs_saved");
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let page = show(&engine, &visit, request, &opened.tab).await?;
    Ok(with_failure_message(page, &said))
}

/// `POST /confessions/settings/panel`: the message whose button lets the members
/// confide. The page stays as it is.
pub async fn post_panel(visit: Visit, request: Page) -> Result<Response, Failure> {
    check_token(&request)?;
    let posted = panel::post_panel(visit.engine(), visit.member.clone());
    let posted = read_answer_or_why::<IgnoredAny>(posted).await;
    let opened = OpenedPage::of(&visit, &request, PATH);
    if let Err(refusal) = posted {
        return Ok(refused(&request, refused_by(refusal), &opened.address()).await);
    }
    let said = text("cfs_panel_sent");
    if !is_from_htmx(&request.headers) {
        return Ok(opened.again(&request, &said).await);
    }
    let unchanged = StatusCode::NO_CONTENT.into_response();
    Ok(with_failure_message(unchanged, &said))
}

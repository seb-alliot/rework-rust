//! What is written from the appeals and from the permissions waiting for an approval.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    ADMIN_APPROVAL,
    writes::{Place, answer, in_path, sent_field},
};
use crate::tab_pages::history::Asked;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{OwnVisit, Visit};
use form_shared::page_form::PageForm;
use guild_moderation::{
    admin_lock,
    ban_appeals::{self, staff_changes},
    formulaires::AppealSettings,
};
use tools::{
    forms::htmx_forms::{check_action, check_token, why_refused},
    writing::translated_texts::text,
};

/// What the member wrote for the one who appeals, if anything.
fn reason(request: &Page) -> Option<&str> {
    let reason = sent_field(request, "reason").trim();
    (!reason.is_empty()).then_some(reason)
}

fn missing(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, &text(why))
}

/// `POST /security/sanctions/appeals/{appeal_id}/items/{item_id}`: the verdict on
/// one of the sanctions contested. The appeal stays open.
pub async fn decide_item(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let (appeal, item) = (in_path(&request, "appeal_id"), in_path(&request, "item_id"));
    let outcome = sent_field(&request, &format!("outcome-{item}"));
    let decided = async {
        check_token(&request)?;
        let place = (appeal.as_str(), item.as_str());
        staff_changes::judge_item(&engine.db, &visit.member, place, outcome, reason(&request)).await
    };
    let said = decided.await.map(|_| Some(text("ba_item_applied")));
    let place = Place::of(&request);
    answer(&engine, &visit, request, place, said).await
}

/// `POST /security/sanctions/appeals/{appeal_id}/{step}`: `decide` on the whole
/// appeal, or ask the member for more with `info`.
pub async fn decide_appeal(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let appeal = in_path(&request, "appeal_id");
    let said = match request.get_path("step") {
        Some("decide") => decide(&engine, &visit, &request, &appeal).await,
        Some("info") => ask_more(&engine, &visit, &request, &appeal).await,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let said = said.map(|said| Some(text(said)));
    let place = Place::of(&request);
    // Decided, it leaves the list it was opened in.
    let place = Place {
        asked: place.asked.without(&["appeal"]),
        ..place
    };
    answer(&engine, &visit, request, place, said).await
}

async fn ask_more(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    appeal: &str,
) -> Result<&'static str, Failure> {
    check_token(request)?;
    let question = reason(request).ok_or_else(|| missing("ba_ask_question"))?;
    staff_changes::ask_more(&engine.db, &visit.member, appeal, question).await?;
    Ok("ba_info_sent")
}

async fn decide(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    appeal: &str,
) -> Result<&'static str, Failure> {
    check_token(request)?;
    let decision = sent_field(request, "decision");
    let is_accepted = decision == "ACCEPTED";
    let reason = reason(request);
    if !is_accepted && reason.is_none() {
        return Err(missing("ba_reason_required"));
    }
    let nothing = StrMap::new();
    let fields = request.prisme.checked_data().unwrap_or(&nothing);
    let outcomes: Vec<(&str, &str)> = fields
        .iter()
        .filter_map(|(name, value)| Some((name.strip_prefix("outcome-")?, value.as_str())))
        .collect();
    let member = &visit.member;
    staff_changes::decide(&engine.db, member, appeal, decision, reason, &outcomes).await?;
    Ok(if is_accepted {
        "ba_accepted_toast"
    } else {
        "ba_denied_toast"
    })
}

/// `POST /security/sanctions/blacklist/{user_id}/remove`: the member may appeal
/// again.
pub async fn allow_again(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let user_id = in_path(&request, "user_id");
    let removed = match check_action(&request).await {
        Ok(()) => ban_appeals::remove_from_blacklist(&engine, &visit.member, &user_id).await,
        Err(why) => Err(why),
    };
    let said = removed.map(|()| Some(text("ba_blacklist_removed")));
    let place = Place::of(&request);
    answer(&engine, &visit, request, place, said).await
}

/// `POST /security/sanctions/admin-approval/{request_id}`
pub async fn decide_approval(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let id = in_path(&request, "request_id");
    let decided = async {
        check_token(&request)?;
        let reason = reason(&request).unwrap_or_default();
        let decision = sent_field(&request, "decision");
        admin_lock::decision::decide(&engine.db, &visit.member, &id, decision, reason).await
    };
    let decided = decided.await;
    let place = Place {
        tab: ADMIN_APPROVAL,
        asked: Asked::default(),
    };
    answer(&engine, &visit, request, place, decided.map(|_| None)).await
}

/// Writes the settings of the appeals.
pub(super) async fn write_config(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
) -> Result<(), Failure> {
    let form = request.form::<AppealSettings>(AppealSettings::NAME);
    let form = ValidationForm::try_form(form, request).await;
    let form = form.map_err(|form| why_refused(form.forms()))?.into_form();
    let sent = request.prisme.checked_data().cloned().unwrap_or_default();
    let config = form.settings(&sent);
    ban_appeals::save_settings(engine, &visit.member, &config).await?;
    Ok(())
}

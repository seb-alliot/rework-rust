//! The identity check, and the role it gives.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use super::{answer, answer_to_field, save_setting};
use crate::{PATH, identity_writes};
use base::common::web::response::Failure;
use formulaires::regulation::{AcceptanceRole, CaptchaSettings};
use guild_raid_protection::settings as raid_protection;
use pages_core::dashboard::shared::{
    forms::htmx_forms::{check_action, is_from_htmx, refused, why_refused, with_failure_message},
    page::{
        member_visit::{OwnVisit, Visit},
        opened_page::OpenedPage,
    },
    writing::translated_texts::text,
};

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
    Ok(with_failure_message(
        StatusCode::NO_CONTENT.into_response(),
        &said,
    ))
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

//! Saving the identity check, for the two pages that show it. It is a module of its
//! own, whose settings close with it: turned on before they are written, off after.
use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use forms_regulation::IdentityCheck;
use guild_core::modules::switch;
use guild_members::verification::{security_verification, settings_changes, start_message};
use tools::forms::htmx_forms::{check_action, why_refused};

const SECURITY_VERIFICATION: &str = "security_verification";

/// `with_warns`: see `IdentityCheck::settings`.
pub async fn save(
    engine: &AEngine,
    visit: &Visit,
    request: &Page,
    with_warns: bool,
) -> Result<(), Failure> {
    let form = request.form::<IdentityCheck>(IdentityCheck::NAME);
    let settings = match ValidationForm::try_form(form, request).await {
        Ok(form) => form.into_form().settings(with_warns),
        Err(form) => return Err(why_refused(form.forms())),
    };
    let (db, member) = (&engine.db, &visit.member);
    let is_asked_on = settings["verificationEnabled"] == true;
    let was_running = security_verification::is_running(db, member).await?;
    if is_asked_on && !was_running {
        turn_module(engine, visit, true).await?;
    }
    if is_asked_on || was_running {
        settings_changes::change(engine, member, &settings).await?;
    }
    if !is_asked_on && was_running {
        turn_module(engine, visit, false).await?;
    }
    Ok(())
}

async fn turn_module(engine: &AEngine, visit: &Visit, is_on: bool) -> Result<(), Failure> {
    let status = if is_on { switch::ON } else { "inactive" };
    switch::switch(engine, &visit.member, SECURITY_VERIFICATION, status).await?;
    Ok(())
}

/// The message with its button goes in the channel picked, saved or not.
pub async fn deploy(visit: &Visit, request: &Page) -> Result<(), Failure> {
    check_action(request).await?;
    let channel = request
        .prisme
        .checked_data()
        .and_then(|sent| sent.get("verificationChannelId"))
        .map_or("", String::as_str);
    let Extension(engine) = visit.engine();
    start_message::deploy(&engine, &visit.member, channel).await
}

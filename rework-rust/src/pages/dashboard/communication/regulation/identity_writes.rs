//! Saving the identity check, for the two pages that show it. It is a module of its
//! own, whose settings close with it: turned on before they are written, off after.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use base::common::web::response::Failure;
use formulaires::regulation::IdentityCheck;
use guild_core::modules::switch;
use guild_members::verification::security_verification;
use pages_core::dashboard::{
    communication::answers::{ask_bot, from_bot},
    shared::{
        forms::htmx_forms::{check_action, why_refused},
        page::member_visit::Visit,
    },
};

/// The module is turned on and off by the bot, as are the word statistics.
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
        if security_verification::starts_word_statistics(db, member, &settings).await? {
            let settings = Value::Object(settings);
            ask_bot(visit, Method::PATCH, "/verification", &settings).await?;
        } else {
            security_verification::change(engine, member, &settings).await?;
        }
    }
    if !is_asked_on && was_running {
        turn_module(engine, visit, false).await?;
    }
    Ok(())
}

async fn turn_module(engine: &AEngine, visit: &Visit, is_on: bool) -> Result<(), Failure> {
    let status = if is_on { "active" } else { "inactive" };
    let path = "/modules/security_verification";
    let answer = ask_bot(visit, Method::PUT, path, &json!({ "status": status })).await?;
    switch::record_answer(engine, &visit.member, answer).await
}

/// The bot posts the message with its button in the channel picked, saved or not.
pub async fn deploy(visit: &Visit, request: &Page) -> Result<(), Failure> {
    check_action(request).await?;
    let channel = request
        .prisme
        .checked_data()
        .and_then(|sent| sent.get("verificationChannelId"))
        .map_or("", String::as_str);
    let path = format!("/api/verify/{}/deploy", visit.guild_id());
    visit
        .send_to_bot_at(Method::POST, &path, &json!({ "channelId": channel }))
        .await
        .map(|_| ())
        .map_err(from_bot)
}

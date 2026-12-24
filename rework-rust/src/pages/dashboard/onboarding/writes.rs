//! What the setup writes with a form: the server's language and time, what another bot
//! left, and the setup put off. The scripts send them (`sendForm` of `server.js`) and
//! open the next step: nothing here draws again.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use crate::{
    bot::relay::Refusal,
    common::{request::JsonBody, response::Failure},
    formulaires::{
        bot_migration::TickedProposals,
        server_settings::{BotLanguage, TimeZone},
    },
    guild::{onboarding as saved_setup, timezone},
    pages::dashboard::shared::{
        htmx_forms::{check_action, leaving_for, saying, saying_partly, why_refused},
        member_visit::Visit,
        page_links::home_of,
        refusal_texts,
        route_answers::read_answer_or_why,
        translated_texts::text_with,
    },
};

/// `POST …/language`: the bot writes its published panels again in the new language.
pub async fn save_language(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<BotLanguage>(&request, BotLanguage::NAME).await?;
    let body = json!({ "language": form.cleaned::<String>("language") });
    let written = visit.send_to_bot(Method::PATCH, "/language", &body).await;
    written.map_err(told)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `POST …/timezone`.
pub async fn save_timezone(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<TimeZone>(&request, TimeZone::NAME).await?;
    let body = JsonBody(json!({ "timezone": form.cleaned::<String>("timezone") }));
    let written = timezone::write(visit.engine(), visit.member.clone(), body);
    let written = read_answer_or_why::<Value>(written).await;
    written.map_err(told)?;
    Ok(StatusCode::NO_CONTENT.into_response())
}

/// `POST …/migration`: the bot, which found them, takes over what is kept. Answers how
/// many it did.
pub async fn take_over(visit: Visit, request: Page) -> Result<Response, Failure> {
    let form = accepted::<TickedProposals>(&request, TickedProposals::NAME).await?;
    let body = json!({ "keys": form.keys() });
    let answer = visit
        .send_to_bot(Method::POST, "/migration/apply", &body)
        .await
        .map_err(told)?;
    let count = |name: &str| answer[name].as_array().map_or(0, Vec::len);
    let (applied, skipped) = (count("applied"), count("skipped"));
    let counted = Json(json!({ "applied": applied })).into_response();
    let (applied, skipped_too) = (applied.to_string(), skipped.to_string());
    Ok(if skipped > 0 {
        let numbers = [("applied", &*applied), ("skipped", &*skipped_too)];
        saying_partly(counted, &text_with("mig_applied_partial", &numbers))
    } else {
        let numbers = [("count", &*applied)];
        saying(counted, &text_with("onb_migration_applied", &numbers))
    })
}

/// `POST …/defer`: leaves for the dashboard, which offers to finish.
pub async fn defer(visit: Visit, request: Page) -> Result<Response, Failure> {
    check_action(&request).await?;
    let body = JsonBody(json!({ "deferred": true }));
    let ended = saved_setup::complete(visit.engine(), visit.member.clone(), body);
    let ended = read_answer_or_why::<Value>(ended).await;
    ended.map_err(told)?;
    Ok(leaving_for(&request, &home_of(visit.guild_id())))
}

fn told(refusal: Refusal) -> Failure {
    Failure::refused(refusal.status, &refusal_texts::why(refusal))
}

/// The form named `name`, once Runique takes it.
async fn accepted<F: RuniqueForm>(request: &Page, name: &'static str) -> Result<F, Failure> {
    match ValidationForm::try_form(request.form::<F>(name), request).await {
        Ok(form) => Ok(form.into_form()),
        Err(form) => Err(why_refused(form.forms())),
    }
}

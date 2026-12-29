//! What the page changes: the bot, its connection, its profile. The bot may then serve
//! the server's domain or stop: this server reads the domains again at once.
use runique::{
    axum::http::Method,
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    serde::de::DeserializeOwned,
    success,
};

use super::{
    Just, PATH,
    bot_answers::{Answer, Changed, Tried},
    show_page_again,
};
use base_bot::relay::Refusal;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use forms_custom_bot::{BotProfile, BotToken};
use guild_settings::kotbo_name;
use tools::{
    answers::refusal_texts,
    forms::htmx_forms::{check_action, leaving_for, refused, why_refused},
    page::page_links::link_to,
    writing::translated_texts::{text, text_with},
};

/// `POST /custom-bot/{change}`: the bot starts, stops and moves the other one.
pub async fn change_bot(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let change = request.get_path("change").unwrap_or_default().to_string();
    if let "kotbo-name-on" | "kotbo-name-off" = change.as_str() {
        return change_kotbo_name(&engine, &visit, request, change == "kotbo-name-off").await;
    }
    let (method, path, body) = match change.as_str() {
        "start" | "stop" | "switch" | "revert" => {
            (Method::POST, format!("{PATH}/{change}"), json!({}))
        }
        "verify-domain" => (Method::POST, format!("{PATH}/domain/verify"), json!({})),
        "own-bot-on" => (Method::PATCH, PATH.to_string(), json!({ "enabled": true })),
        "own-bot-off" => (Method::PATCH, PATH.to_string(), json!({ "enabled": false })),
        "domain-only-on" | "domain-only-off" => {
            let is_only = change == "domain-only-on";
            let body = json!({ "customDomainOnly": is_only });
            (Method::PATCH, PATH.to_string(), body)
        }
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let changed: Changed = match send(&visit, method, &path, &body).await {
        Ok(changed) => changed,
        Err(refusal) => return Ok(refused_by_bot(&visit, &request, refusal).await),
    };
    guild_custom_domains::refresh(&engine.db).await;
    let mut just = Just::default();
    let mut said = None;
    let mut failed = None;
    match change.as_str() {
        "start" => {
            just.waiting = Some(0);
            said = Some(text("cb_bot_starting"));
        }
        "stop" => said = Some(text("cb_bot_stopped")),
        "revert" => said = Some(text("cbd_reverted")),
        "switch" => {
            // The server is now served by its own bot: this dashboard no longer
            // sees it.
            success!(request.notices => text("cbd_switched"));
            let address = changed.dashboard_url.map_or_else(
                || link_to(visit.guild_id(), PATH),
                |dashboard| format!("{dashboard}/?guild={}", visit.guild_id()),
            );
            return Ok(leaving_for(&request, &address));
        }
        "verify-domain" if changed.verified => said = Some(text("cbd_domain_verified")),
        "verify-domain" => failed = Some(text("cbd_domain_not_ready")),
        "domain-only-on" | "domain-only-off" => said = Some(text("cb_config_saved")),
        _ => failed = partial(&changed),
    }
    just.checks = changed.checks;
    show_page_again(&engine, &visit, request, just, said, failed).await
}

/// Whether the messages on Discord still say "Kotbo".
async fn change_kotbo_name(
    engine: &AEngine,
    visit: &Visit,
    request: Page,
    is_hidden: bool,
) -> Result<Response, Failure> {
    let back = link_to(visit.guild_id(), PATH);
    match kotbo_name::hide(engine, &visit.member, is_hidden).await {
        Ok(true) => {}
        Ok(false) => return Ok(StatusCode::NOT_FOUND.into_response()),
        Err(failure) => return Ok(refused(&request, failure, &back).await),
    }
    let said = Some(text("cb_config_saved"));
    show_page_again(engine, visit, request, Just::default(), said, None).await
}

/// `POST /custom-bot/token`: tried on Discord, then kept; the application's id is
/// that of its bot.
pub async fn connect_bot(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let back = link_to(visit.guild_id(), PATH);
    let sent = request.form::<BotToken>(BotToken::NAME);
    let form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => return Ok(refused(&request, why_refused(form.forms()), &back).await),
    };
    let token = form.token();
    let validate = format!("{PATH}/validate");
    let tried: Tried = match send(
        &visit,
        Method::POST,
        &validate,
        &json!({ "botToken": token }),
    )
    .await
    {
        Ok(tried) => tried,
        Err(refusal) => return Ok(refused_by_bot(&visit, &request, refusal).await),
    };
    let Some(found) = tried.bot.filter(|_| tried.valid) else {
        let why = tried.error.unwrap_or_else(|| text("cb_token_invalid"));
        let failure = Failure::refused(StatusCode::BAD_REQUEST, &why);
        return Ok(refused(&request, failure, &back).await);
    };
    let known = visit.ask_bot::<Answer>(PATH).await;
    let has_client = known
        .and_then(|answer| answer.config)
        .and_then(|config| config.bot_client_id)
        .is_some_and(|id| !id.is_empty());
    let mut body = json!({ "botToken": token });
    if !has_client {
        body["botClientId"] = found.id.as_str().into();
    }
    let changed: Changed = match send(&visit, Method::PATCH, PATH, &body).await {
        Ok(changed) => changed,
        Err(refusal) => return Ok(refused_by_bot(&visit, &request, refusal).await),
    };
    guild_custom_domains::refresh(&engine.db).await;
    let mut just = Just::default();
    let mut failed = None;
    if changed.config.is_some_and(|config| config.is_running) {
        let start = format!("{PATH}/start");
        match send::<Value>(&visit, Method::POST, &start, &json!({})).await {
            Ok(_) => just.waiting = Some(0),
            Err(refusal) => failed = Some(refusal_texts::refusal_text(refusal)),
        }
    }
    let said = text_with(
        "cb_token_valid",
        &[("name", &found.username), ("id", &found.id)],
    );
    show_page_again(&engine, &visit, request, just, Some(said), failed).await
}

/// `POST /custom-bot/profile`: what the bot is called, looks like and does, and
/// the domain of its dashboard. What Discord refuses of it is said.
pub async fn save_profile(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let sent = request.form::<BotProfile>(BotProfile::NAME);
    let mut form = match ValidationForm::try_form(sent, &request).await {
        Ok(form) => form.into_form(),
        Err(form) => {
            let back = link_to(visit.guild_id(), PATH);
            return Ok(refused(&request, why_refused(form.forms()), &back).await);
        }
    };
    let nothing = StrMap::new();
    let body = form.body(request.prisme.checked_data().unwrap_or(&nothing));
    let changed: Changed = match send(&visit, Method::PATCH, PATH, &body).await {
        Ok(changed) => changed,
        Err(refusal) => return Ok(refused_by_bot(&visit, &request, refusal).await),
    };
    guild_custom_domains::refresh(&engine.db).await;
    form.forms_mut().clear_values();
    let just = Just {
        profile_form: Some(form),
        ..Just::default()
    };
    let said = Some(text("cb_config_saved"));
    show_page_again(&engine, &visit, request, just, said, partial(&changed)).await
}

async fn send<T: DeserializeOwned>(
    visit: &Visit,
    method: Method,
    path: &str,
    body: &Value,
) -> Result<T, Refusal> {
    let answer = visit.send_to_bot(method, path, body).await?;
    Ok(serde_json::from_value(answer).map_err(|_| StatusCode::BAD_GATEWAY)?)
}

async fn refused_by_bot(visit: &Visit, request: &Page, refusal: Refusal) -> Response {
    let failure = refusal_texts::refused_by_bot(refusal);
    refused(request, failure, &link_to(visit.guild_id(), PATH)).await
}

/// What Discord refused of the profile, if anything.
fn partial(changed: &Changed) -> Option<String> {
    let details = changed.profile_errors.join(" · ");
    (!details.is_empty()).then(|| text_with("cbd_profile_partial", &[("details", &details)]))
}

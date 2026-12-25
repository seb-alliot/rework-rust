//! `PUT /api/dashboard/guilds/{guild_id}/modules/{module_id}`: turns a module on
//! or off. The bot decides: it knows the member's rights, the plan and the
//! modules that follow. What it changed is then written here too, as `state` and
//! the pages read this server's database, not the bot's.
use runique::{
    axum::{
        body::{Body, to_bytes},
        http::{self, header},
    },
    prelude::{serde_json::json, *},
};
use sea_orm::TransactionTrait;

use crate::{
    access::{InGuild, Own},
    features::{self, Changes},
};
use base_bot::relay::forward_to_bot;
use base_cache::shared_with_bot::forget_server_at_once;
use base_settings::SETTINGS;
use base_web::response::Failure;

/// With `OPEN_ALL`, what the bot would have answered when it refuses to turn the
/// module `key` on for want of a plan: its own database keeps the free one.
/// `None` for any other refusal, and always without `OPEN_ALL`.
pub fn opened_anyway(refusal: StatusCode, key: &str) -> Option<serde_json::Value> {
    if !SETTINGS.open_all || refusal != StatusCode::PAYMENT_REQUIRED {
        return None;
    }
    let module = super::find(key)?;
    let needed: Vec<&str> = super::requirements(module)
        .into_iter()
        .map(|required| required.key.as_str())
        .collect();
    Some(json!({
        "moduleKey": module.key,
        "enabled": true,
        "enabledRequirements": needed,
    }))
}

/// The largest answer read from the bot: a few module keys.
const LARGEST_ANSWER: usize = 64 * 1024;

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Switched {
    module_key: String,
    enabled: bool,
    /// Turned on with it.
    #[serde(default)]
    enabled_requirements: Vec<String>,
    /// Turned off with it.
    #[serde(default)]
    disabled_dependents: Vec<String>,
}

pub async fn switch_module(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    mut request: http::Request<Body>,
) -> Result<Response, Failure> {
    // Read here before the browser: not compressed.
    request.headers_mut().remove(header::ACCEPT_ENCODING);
    let path = request.uri().path().to_owned();
    let answer = forward_to_bot(request).await;
    let key = path.rsplit('/').next().unwrap_or_default();
    if let Some(opened) = opened_anyway(answer.status(), key) {
        record_answer(&engine, &member, opened.clone()).await?;
        return Ok(Json(opened).into_response());
    }
    // Refused, or put off until later (202): nothing changed yet.
    if answer.status() != StatusCode::OK {
        return Ok(answer);
    }
    let (parts, body) = answer.into_parts();
    let Ok(body) = to_bytes(body, LARGEST_ANSWER).await else {
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    let Ok(switched) = serde_json::from_slice::<Switched>(&body) else {
        tracing::error!("réponse du bot illisible après le changement d'un module");
        return Ok(StatusCode::BAD_GATEWAY.into_response());
    };
    record(&engine, &member, switched).await?;
    Ok(Response::from_parts(parts, Body::from(body)))
}

/// Writes here what the bot, asked by a page, answered it changed. An answer
/// that names nothing changed is that of a change put off until later.
pub async fn record_answer(
    engine: &AEngine,
    member: &InGuild,
    answer: serde_json::Value,
) -> Result<(), Failure> {
    match serde_json::from_value::<Switched>(answer) {
        Ok(switched) => record(engine, member, switched).await,
        Err(_) => Ok(()),
    }
}

async fn record(engine: &AEngine, member: &InGuild, switched: Switched) -> Result<(), Failure> {
    let on = switched.enabled_requirements.iter().map(|key| (key, true));
    let off = switched.disabled_dependents.iter().map(|key| (key, false));
    let transaction = engine.db.begin().await?;
    for (key, enabled) in [(&switched.module_key, switched.enabled)]
        .into_iter()
        .chain(on)
        .chain(off)
    {
        let changes = Changes {
            enabled: Some(enabled),
            ..Default::default()
        };
        features::change(&transaction, &member.guild_id, key, changes).await?;
    }
    transaction.commit().await?;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}

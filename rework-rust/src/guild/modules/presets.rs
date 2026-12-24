//! `POST /api/dashboard/guilds/{guild_id}/presets`: a set of modules turned on at
//! once by the bot. The modules it then runs are written here too, for the same
//! reason as in `switch`.
use runique::{
    axum::{
        body::Body,
        http::{self, header},
    },
    prelude::*,
};
use sea_orm::TransactionTrait;

use super::{MODULES, plan::FREE};
use crate::{
    bot::relay::{forward_to_bot, read_from_bot},
    cache::shared_with_bot::forget_server_at_once,
    common::response::Failure,
    guild::{
        access::{InGuild, Own},
        features::{self, Changes},
    },
};

/// What is read of the server's state, as the bot sees it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Applied {
    #[serde(default)]
    plan: Option<String>,
    module_states: HashMap<String, bool>,
}

pub async fn apply(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    request: http::Request<Body>,
) -> Result<Response, Failure> {
    let (mut parts, body) = request.into_parts();
    let answer = forward_to_bot(http::Request::from_parts(parts.clone(), body)).await;
    if answer.status() != StatusCode::OK {
        return Ok(answer);
    }
    // They describe the body of the request that was just sent.
    for name in [
        header::CONTENT_LENGTH,
        header::CONTENT_TYPE,
        header::TRANSFER_ENCODING,
    ] {
        parts.headers.remove(name);
    }
    let state = format!("/api/dashboard/guilds/{}/state", member.guild_id);
    let applied: Applied = match read_from_bot(&parts, &state).await {
        Ok(applied) => applied,
        Err(status) => {
            tracing::error!(%status, "modules illisibles après un préréglage");
            return Ok(answer);
        }
    };

    record(&engine, &member, applied).await?;
    Ok(answer)
}

/// Writes here the modules the bot runs, `applied`, once it applied a set.
pub async fn record(engine: &AEngine, member: &InGuild, applied: Applied) -> Result<(), Failure> {
    let plan = applied.plan.as_deref().unwrap_or(FREE);
    let transaction = engine.db.begin().await?;
    // A module its plan closes doesn't say what the server chose for it.
    for module in MODULES
        .iter()
        .filter(|module| !module.core && module.is_in(plan))
    {
        let Some(enabled) = applied.module_states.get(&module.key) else {
            continue;
        };
        let changes = Changes {
            enabled: Some(*enabled),
            ..Default::default()
        };
        features::change(&transaction, &member.guild_id, &module.key, changes).await?;
    }
    transaction.commit().await?;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}

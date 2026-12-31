//! The newcomers Shield held without a challenge: they have it once the alert is over, the
//! first come first.
// Bot: captchaService.ts, `releaseFrozenCaptchas`.
use runique::prelude::{serde_json::Value, *};

use super::{Captcha, sessions, start};
use crate::{refused, settings};
use base_discord::server_content::server;
use discord_shared::{
    failures::Failed,
    module::{Request, Requested},
};
use entities_protection::captcha_session::{Entity, Model as Session};

/// Asked when Shield comes back to 3 or more. Not waited for: hundreds can be held.
pub const RELEASE: Requested = Requested {
    name: "held_newcomers",
    run: |request| Box::pin(release_apart(request)),
};

async fn release_apart(request: &Request) -> Result<Value, Failed> {
    let (engine, guild_id) = (request.engine.clone(), request.guild_id.clone());
    tokio::spawn(async move {
        match release(&engine, &guild_id).await {
            Ok(released) => tracing::info!(guild_id, released, "captchas retenus envoyés"),
            Err(failure) => {
                tracing::error!(%failure, guild_id, "captchas retenus non envoyés");
            }
        }
    });
    Ok(Value::Null)
}

/// Gives how many had their challenge.
async fn release(engine: &AEngine, guild_id: &str) -> Result<usize, Failed> {
    let db = &engine.db;
    let Some(settings) = settings::read(db, guild_id).await? else {
        return Ok(0);
    };
    let captcha = Captcha::of(engine, &settings).await;
    let held = search!(Entity =>
        GuildId eq guild_id, Status eq sessions::FROZEN, asc CreatedAt)
    .all(db)
    .await?;
    let mut released = 0;
    for session in held {
        match release_one(&captcha, &session).await {
            Ok(true) => released += 1,
            Ok(false) => {}
            Err(failure) => {
                let user_id = session.user_id.as_str();
                tracing::error!(%failure, guild_id, user_id, "captcha retenu non envoyé");
            }
        }
    }
    Ok(released)
}

/// `false` for who left meanwhile.
async fn release_one(captcha: &Captcha<'_>, session: &Session) -> Result<bool, Failed> {
    let member = server::ask_member(&session.guild_id, &session.user_id).await;
    let Some(member) = member.map_err(refused)? else {
        sessions::close(captcha.db(), session, sessions::EXPIRED).await?;
        return Ok(false);
    };
    start::start(captcha, &member, false, None).await?;
    Ok(true)
}

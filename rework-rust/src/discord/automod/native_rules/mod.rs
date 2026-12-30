//! The rules Kotbo keeps in Discord's own AutoMod, which blocks messages and nicknames
//! before anybody sees them. They are written again when the dashboard changes a filter,
//! a refused word or how nicknames are checked, and at no other time.
// Bot: autoModService.ts, `syncDiscordAutoModRules`, `syncDiscordAutoModProfileRule`;
// afterRustWrite.ts, `writeNativeAutoMod`.
pub mod filters;
mod nicknames;
mod written;

use runique::prelude::AEngine;
use runique::prelude::serde_json::Value;

use base_redis::native_rules::{COPY_FILTERS, COPY_NICKNAMES};
use discord_shared::{
    failures::Failed,
    module::{Request, Requested},
};
use guild_automod::filters::of_server;

use crate::turns::wait_for_turn;
use written::OnDiscord;

/// Asked by the dashboard, as the next one.
pub const ON_FILTERS: Requested = Requested {
    name: COPY_FILTERS,
    run: |request| Box::pin(on_filters_changed(request)),
};
pub const ON_NICKNAMES: Requested = Requested {
    name: COPY_NICKNAMES,
    run: |request| Box::pin(on_nicknames_changed(request)),
};

async fn on_filters_changed(request: &Request) -> Result<Value, Failed> {
    let (engine, guild_id) = (&request.engine, request.guild_id.as_str());
    let _turn = wait_for_turn(turn_of(guild_id)).await;
    // Read in its turn: the last change is the one that stays.
    let settings = of_server(&engine.db, guild_id).await?;
    let discord = OnDiscord::read(&engine.db, guild_id).await?;
    filters::copy(&discord, &settings).await;
    copy_nicknames(engine, guild_id, &discord).await
}

async fn on_nicknames_changed(request: &Request) -> Result<Value, Failed> {
    let (engine, guild_id) = (&request.engine, request.guild_id.as_str());
    let _turn = wait_for_turn(turn_of(guild_id)).await;
    let discord = OnDiscord::read(&engine.db, guild_id).await?;
    copy_nicknames(engine, guild_id, &discord).await
}

async fn copy_nicknames(
    engine: &AEngine,
    guild_id: &str,
    discord: &OnDiscord,
) -> Result<Value, Failed> {
    nicknames::copy(&engine.db, guild_id, discord).await?;
    Ok(Value::Null)
}

/// Two copies at once would each find a rule missing, and create it twice.
fn turn_of(guild_id: &str) -> String {
    format!("native-rules:{guild_id}")
}

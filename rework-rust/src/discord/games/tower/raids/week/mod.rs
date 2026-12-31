//! The raid of the week, followed every minute (`runRaidCycle` of `rpgRaidService.ts`), or
//! settled before its hour when a season of clans ends.
mod messages;

use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use base_database::data_server::data_server_of;
use discord_shared::{
    checks::failures::Failed,
    module::{Request, Requested},
    server::servers::is_served_here,
};
use entities_games::{
    economy_config::Model as Settings,
    rpg_raid::{Entity, Model as Raid},
};
use guild_economy::raids::{
    assaults::open_raid,
    raid_start::announce,
    week::{self, Settling},
};
use guild_progression::{characters::GUILDS, clans::SETTLE_RAID, game_settings};

/// Every minute: closes the raids that are over, then opens, shows and plans those of each
/// server. One that fails doesn't hold back the others.
pub async fn run_cycle(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    for raid in week::over(db, is_served_here).await? {
        if let Err(error) = close(engine, &raid, false).await {
            tracing::error!(%error, guild_id = %raid.guild_id, "raid non clos");
        }
    }
    for settings in week::servers_on(db, is_served_here).await? {
        if let Err(error) = follow(db, &settings).await {
            tracing::error!(%error, guild_id = %settings.guild_id, "raid non suivi");
        }
    }
    Ok(())
}

async fn follow(db: &ADb, settings: &Settings) -> Result<(), DbErr> {
    week::open_due(db, settings).await?;
    if let Some(raid) = open_raid(db, &settings.guild_id).await? {
        if raid.announced_at.is_none() {
            announce(db, &raid, settings).await;
        } else {
            messages::refresh(db, &raid).await?;
        }
    }
    week::plan_next(db, settings).await
}

/// Pays the teams, closes the raid and tells how it went.
async fn close(engine: &AEngine, raid: &Raid, is_early: bool) -> Result<(), DbErr> {
    if !raid.settle(engine).await? {
        return Ok(());
    }
    let db = &engine.db;
    let settings = game_settings::of_server(db, &raid.guild_id).await?;
    if settings.raid_announce == "NONE" {
        return Ok(());
    }
    messages::tell_end(db, raid, is_early).await
}

/// What is asked before a season of clans ends: the points of the raid belong to it. A raid
/// of the guilds of the game has nothing to do with the seasons.
pub const SETTLED_FOR_SEASON: Requested = Requested {
    name: SETTLE_RAID,
    run: |request| Box::pin(settle_for_season(request)),
};

/// `{ settled }`.
async fn settle_for_season(request: &Request) -> Result<Value, Failed> {
    let db = &request.engine.db;
    let data_id = data_server_of(db, &request.guild_id, Entity).await;
    let raid = open_raid(db, &data_id).await?;
    let raid = raid.filter(|raid| raid.team_mode != GUILDS);
    if let Some(raid) = &raid {
        close(&request.engine, raid, true).await?;
    }
    Ok(json!({ "settled": raid.is_some() }))
}

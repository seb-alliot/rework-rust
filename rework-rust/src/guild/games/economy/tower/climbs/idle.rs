//! The climbs left idle: closed even for who never comes back, and told to them once.
use runique::{
    chrono::TimeDelta,
    prelude::{serde_json::Value, *},
};

use super::{ACTIVE, Mode, PlayedTower, Settlement, UnderWay, record::NewRecord, unreadable};
use crate::formulaires::towers::tower_settings::IDLE_MINUTES;
use base_database::db::now;
use entities_games::{
    economy_config::Model as Settings, rpg_tower_profile as climber, rpg_tower_run as run,
};
use guild_progression::{
    game_settings,
    players::{Member, Playing},
};

/// The climbs closed at once on a server.
const AT_ONCE: u64 = 200;

/// Settles the climbs idle for longer than their server allows, on those `is_ours`. One
/// that fails doesn't hold back the others. Gives the records to announce.
// Bot: `expireIdleTowerRuns` read the 200 oldest climbs of all the servers: those of a
// server that waits for long kept the others from ever being closed.
pub async fn sweep(engine: &AEngine, is_ours: fn(&str) -> bool) -> Result<Vec<NewRecord>, DbErr> {
    let db = &engine.db;
    let limit = now() - TimeDelta::minutes(i64::from(*IDLE_MINUTES.start()));
    let guild_ids: Vec<String> = search!(run::Entity => Status eq ACTIVE, LastActionAt lt limit)
        .into_select()
        .select_only()
        .column(run::Column::GuildId)
        .distinct()
        .into_tuple()
        .all(db)
        .await?;
    let mut records = Vec::new();
    for guild_id in guild_ids.iter().filter(|id| is_ours(id)) {
        if let Err(error) = sweep_server(engine, guild_id, &mut records).await {
            tracing::error!(%error, guild_id, "ascensions inactives illisibles");
        }
    }
    Ok(records)
}

async fn sweep_server(
    engine: &AEngine,
    guild_id: &str,
    records: &mut Vec<NewRecord>,
) -> Result<(), DbErr> {
    let db = &engine.db;
    let tower = PlayedTower::of_server(db, guild_id).await?;
    // Every mode waits for as long: that time is a setting of the plain tower.
    let Some(limit) = super::under_way::idle_before(&tower) else {
        return Ok(());
    };
    let idle = search!(run::Entity =>
        GuildId eq guild_id, Status eq ACTIVE, LastActionAt lt limit, asc LastActionAt)
    .limit(AT_ONCE)
    .all(db)
    .await?;
    if idle.is_empty() {
        return Ok(());
    }
    let clans = if idle.iter().any(|run| Mode::of(run) == Mode::Clan) {
        Some(PlayedTower::of_clans(db, guild_id).await?)
    } else {
        None
    };
    let settings = game_settings::of_server(db, guild_id).await?;
    let mut closed = 0;
    for run in idle {
        let is_clan = Mode::of(&run) == Mode::Clan;
        let tower = clans.as_ref().filter(|_| is_clan).unwrap_or(&tower);
        let run_id = run.id.clone();
        match close(engine, &settings, run, tower.clone()).await {
            Ok(settled) => {
                closed += i32::from(!settled.already_settled);
                records.extend(settled.record);
            }
            Err(error) => tracing::error!(%error, run_id, "ascension inactive non soldée"),
        }
    }
    if closed > 0 {
        tracing::info!(guild_id, closed, "ascensions inactives soldées");
    }
    Ok(())
}

async fn close(
    engine: &AEngine,
    settings: &Settings,
    run: run::Model,
    tower: PlayedTower,
) -> Result<Settlement, DbErr> {
    let (guild_id, user_id) = (run.guild_id.clone(), run.user_id.clone());
    let player = Member {
        engine,
        guild_id: &guild_id,
        user_id: &user_id,
        settings,
    };
    let climb = UnderWay::read(run, tower)?;
    let settled = climb.settle(&player, climb.idle_ending(), true).await?;
    // Closed meanwhile by the player: they already know how it ended.
    if !settled.already_settled {
        write(&player, &settled).await?;
    }
    Ok(settled)
}

/// Keeps for the next visit of the player how their climb ended, when another screen opens
/// over it. The record goes without its picture, which is drawn above this crate.
pub(super) async fn keep(player: &impl Playing, settled: Settlement) {
    if settled.already_settled {
        return;
    }
    if let Err(error) = write(player, &settled).await {
        let user_id = player.user_id();
        tracing::warn!(%error, user_id, "bilan d'une ascension de la Tour non gardé");
    }
    if let Some(record) = settled.record {
        record.announce(player.db(), None).await;
    }
}

async fn write(player: &impl Playing, settled: &Settlement) -> Result<(), DbErr> {
    let settled = serde_json::to_value(settled).map_err(unreadable)?;
    climber::Entity::update_many()
        .col_expr(climber::Column::PendingSettlement, Expr::value(settled))
        .col_expr(climber::Column::UpdatedAt, Expr::value(now()))
        .filter(climber::Column::GuildId.eq(player.data_id()))
        .filter(climber::Column::UserId.eq(player.user_id()))
        .exec(player.db())
        .await?;
    Ok(())
}

/// Reads it and takes it away: two screens opened at once don't both show it.
pub(super) async fn take_kept(player: &impl Playing) -> Result<Option<Settlement>, DbErr> {
    let (db, data_id, user_id) = (player.db(), player.data_id(), player.user_id());
    let kept: Option<(String, Value)> = search!(climber::Entity =>
        GuildId eq data_id, UserId eq user_id, PendingSettlement not_null)
    .into_select()
    .select_only()
    .columns([climber::Column::Id, climber::Column::PendingSettlement])
    .into_tuple()
    .one(db)
    .await?;
    let Some((climber_id, kept)) = kept else {
        return Ok(None);
    };
    let taken = climber::Entity::update_many()
        .col_expr(
            climber::Column::PendingSettlement,
            Expr::value(None::<Value>),
        )
        .col_expr(climber::Column::UpdatedAt, Expr::value(now()))
        .filter(climber::Column::Id.eq(climber_id))
        .filter(climber::Column::PendingSettlement.is_not_null())
        .exec(db)
        .await?;
    if taken.rows_affected == 0 {
        return Ok(None);
    }
    let settled = serde_json::from_value(kept);
    Ok(settled
        .inspect_err(|error| tracing::warn!(%error, user_id, "bilan de la Tour illisible"))
        .ok())
}

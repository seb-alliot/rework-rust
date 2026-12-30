//! When the drops fall: each kind of each server has its own time, and waits for its turn.
use runique::chrono::TimeDelta;
use runique::prelude::*;
use runique::sea_orm::Condition;

use super::{
    super::{
        history::DROPS,
        settings::{ITEM, ShownServerSettings, shown_kind, with_drops_on},
    },
    activity,
    chance::{self, SHORTEST_GAP},
    modes::Mode,
    module_of,
    publishing::publish,
    running_modules,
};
use base_database::{data_server::data_server, db::now};
use base_web::response::Failure;
use entities_games::{
    drop,
    drop_config::{ActiveModel, Column, Entity, Model},
};

/// Publishes the drops whose time has come on the servers `is_ours`, and gives a time to
/// those without one.
pub(super) async fn publish_due(engine: &AEngine, is_ours: fn(&str) -> bool) -> Result<(), DbErr> {
    let db = &engine.db;
    let mut servers = with_drops_on(db).await?;
    servers.retain(|server| is_ours(&server.id));
    if servers.is_empty() {
        return Ok(());
    }
    let guild_ids: Vec<&str> = servers.iter().map(|server| server.id.as_str()).collect();
    let is_due = Condition::any()
        .add(Column::NextDropAt.is_null())
        .add(Column::NextDropAt.lte(now()));
    let due = search!(Entity => GuildId in (guild_ids), Enabled eq true, asc NextDropAt)
        .filter(is_due)
        .all(db)
        .await?;

    // One after the other: the gap between two drops is read from the last one saved.
    for config in &due {
        let Some(server) = servers.iter().find(|server| server.id == config.guild_id) else {
            continue;
        };
        if let Err(failure) = take_turn(db, &server.shown(), config).await {
            let (guild_id, kind) = (&config.guild_id, &config.kind);
            tracing::error!(?failure, guild_id, kind, "tour d'un drop en échec");
        }
    }
    Ok(())
}

async fn take_turn(
    db: &ADb,
    server: &ShownServerSettings<'_>,
    config: &Model,
) -> Result<(), Failure> {
    let settings = shown_kind(config);
    let modes = Mode::on(&settings);
    // Nobody could pick it up, or there is nothing in it.
    if modes.is_empty() || (config.kind == ITEM && settings.items.is_empty()) {
        return Ok(());
    }
    let guild_id = config.guild_id.as_str();
    let modules = running_modules(db, guild_id).await?;
    let pays = module_of(&config.kind).is_some_and(|module| modules.contains(module));
    if !pays || !modules.contains(DROPS) {
        return Ok(());
    }

    let now = now();
    let interval = TimeDelta::minutes(settings.interval_minutes.into());
    let Some(due_at) = config.next_drop_at else {
        move_to(db, config, chance::next_fall(now, interval)?).await?;
        return Ok(());
    };
    let channel_id = settings.channel_id.or(server.drop_channel_id);

    // Before the gap is looked at, as it moves the time this wait is counted from. A drop
    // late by a whole interval falls anyway.
    if settings.activity.min_messages > 0 {
        let is_lively = match channel_id {
            Some(id) => activity::is_lively(&config.id, id, &settings.activity, now).await,
            None => false,
        };
        if !is_lively && now - due_at < interval {
            return Ok(());
        }
        activity::forget(&config.id);
    }

    let data_id = data_server(db, guild_id).await;
    if let Some(last) = last_fall(db, &data_id).await?
        && last + SHORTEST_GAP > now
    {
        move_to(db, config, last + SHORTEST_GAP).await?;
        return Ok(());
    }
    // Before it is published: of two bots that see it due, only one gets it.
    if !move_to(db, config, chance::next_fall(now, interval)?).await? {
        return Ok(());
    }
    let Some(mode) = chance::one_of(&modes)? else {
        return Ok(());
    };
    let Some(channel_id) = channel_id else {
        tracing::warn!(guild_id, kind = config.kind, "aucun salon pour ce drop");
        return Ok(());
    };
    publish(db, &data_id, server, config, mode, channel_id).await
}

/// Gives the drop another time; `false` when it isn't the one read any more.
async fn move_to(db: &ADb, config: &Model, at: NaiveDateTime) -> Result<bool, DbErr> {
    let as_read = match config.next_drop_at {
        Some(read) => Column::NextDropAt.eq(read),
        None => Column::NextDropAt.is_null(),
    };
    let moved = Entity::update_many()
        .set(ActiveModel {
            next_drop_at: Set(Some(at)),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::Id.eq(config.id.as_str()))
        .filter(as_read)
        .exec(db)
        .await?;
    Ok(moved.rows_affected > 0)
}

/// When the last drop fell, on the server or those it shares its data with.
async fn last_fall(db: &ADb, data_id: &str) -> Result<Option<NaiveDateTime>, DbErr> {
    search!(drop::Entity => GuildId eq data_id, desc CreatedAt)
        .into_select()
        .select_only()
        .column(drop::Column::CreatedAt)
        .limit(1)
        .into_tuple()
        .one(db)
        .await
}

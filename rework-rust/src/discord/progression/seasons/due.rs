//! Every hour: the seasons over are closed, those whose date has come opened, and the
//! members told of one about to end.
// Bot: seasonService.ts, `checkAndProgressSeasons`.
use runique::{aliases::ADb, chrono::TimeDelta, prelude::*};

use base_database::db::now;
use discord_shared::{
    checks::failures::Failed,
    server::servers::{is_still_served, runs},
};
use entities_progression::leveling_season::{
    ActiveModel, Column, Entity, Model as Season, SeasonStatus,
};
use guild_leveling::ranked_seasons::{
    season_announcements::tell_reminder,
    season_closing::close,
    season_opening::{Opening, open},
    season_standings::leaderboard,
};

use crate::SEASONS;

/// How long before its end the members are told.
const REMINDED_BEFORE: TimeDelta = TimeDelta::hours(24);
/// One as short has no reminder: it would come with its opening.
const SHORT: TimeDelta = TimeDelta::days(2);
/// The members the reminder names.
const PODIUM: u64 = 3;

pub async fn see_to(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    // Closed first: the next one of a server may start on the same day, and doesn't open
    // while another runs.
    let over = search!(Entity => Status eq SeasonStatus::Active, EndDate lte now())
        .all(db)
        .await?;
    for season in here(engine, over).await? {
        let (guild_id, season_id) = (&season.guild_id, &season.id);
        if let Err(failure) = close(engine, guild_id, season_id).await {
            tracing::error!(?failure, guild_id, season_id, "saison non terminée");
        }
    }

    let due = search!(Entity =>
        Status eq SeasonStatus::Upcoming, StartDate lte now(), asc StartDate)
    .all(db)
    .await?;
    for season in here(engine, due).await? {
        let (guild_id, season_id) = (&season.guild_id, &season.id);
        match open(engine, guild_id, season_id).await {
            Ok(Opening::Done) => tracing::info!(guild_id, season_id, "saison ouverte à sa date"),
            Ok(_) => {}
            Err(failure) => tracing::error!(?failure, guild_id, season_id, "saison non ouverte"),
        }
    }
    remind(engine).await
}

/// Those of the servers this bot serves and that run the module.
async fn here(engine: &AEngine, seasons: Vec<Season>) -> Result<Vec<Season>, DbErr> {
    let mut kept = Vec::with_capacity(seasons.len());
    for season in seasons {
        let guild_id = &season.guild_id;
        if is_still_served(guild_id).await && runs(engine, guild_id, SEASONS).await? {
            kept.push(season);
        }
    }
    Ok(kept)
}

async fn remind(engine: &AEngine) -> Result<(), Failed> {
    let db = &engine.db;
    let now = now();
    let mut ending = search!(Entity =>
        Status eq SeasonStatus::Active, RemindBeforeEnd eq true, ReminderSentAt isnull,
        AnnounceChannelId not_null, EndDate gt now, EndDate lte now + REMINDED_BEFORE)
    .all(db)
    .await?;
    ending.retain(|season| season.end_date - season.start_date > SHORT);
    for season in here(engine, ending).await? {
        if !is_mine_to_remind(db, &season.id, now).await? {
            continue;
        }
        let first = leaderboard(db, &season.guild_id, &season.id, PODIUM).await?;
        tell_reminder(db, &season.guild_id, &season, &first).await;
    }
    Ok(())
}

/// Whether nobody told it yet; it is then said to be.
async fn is_mine_to_remind(db: &ADb, season_id: &str, now: NaiveDateTime) -> Result<bool, DbErr> {
    let reminded = ActiveModel {
        reminder_sent_at: Set(Some(now)),
        updated_at: Set(now),
        ..Default::default()
    };
    let written = Entity::update_many()
        .set(reminded)
        .filter(Column::Id.eq(season_id))
        .filter(Column::ReminderSentAt.is_null())
        .exec(db)
        .await?;
    Ok(written.rows_affected > 0)
}

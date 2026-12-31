//! The opening of a week, deduced from the settings: nothing is planned ahead.
use runique::{chrono::TimeDelta, prelude::*, sea_orm::TryInsertResult};

use super::{ClanTower, OPEN};
use crate::tower::{climbs::PlayedTower, simulation::new_seed};
use base_database::{db::now, server_part::ServerPart};
use base_scheduling::calendar::Rhythm;
use entities_games::{
    economy_config as game,
    rpg_clan_tower_event::{ActiveModel, Column, Entity, Model as Week},
};
use guild_members::member_file::member_profile::reading_zone;
use guild_progression::clans::ServerClans;

/// An opening is announced again for that long, as the raids are.
const ANNOUNCED_AGAIN_WITHIN: TimeDelta = TimeDelta::minutes(10);

impl ClanTower {
    /// Opens the week whose hour has come, unless another one is on these days.
    pub async fn open_due(&self, db: &ADb) -> Result<(), DbErr> {
        let settings = self.settings();
        let weekly = Rhythm {
            is_monthly: false,
            weekday: settings.weekday,
            month_day: 0,
            hour: settings.hour,
        };
        let lasts = TimeDelta::hours(i64::from(settings.duration_hours));
        let zone = reading_zone(db, &self.guild_id, "").await?;
        let now = now();
        // The first opening of a week that isn't over: still to come, or already gone by.
        let starts_at = weekly.next_after(now - lasts, zone);
        let ends_at = starts_at + lasts;
        if starts_at > now || ends_at <= now {
            return Ok(());
        }
        // Bot: only the hour of the opening was compared. Changed in the middle of a week,
        // or not the same on two servers of a network, it opened a second week over the
        // first, with a podium of its own.
        let same_days = search!(Entity =>
            GuildId eq self.data_id.as_str(), StartsAt lt ends_at, EndsAt gt starts_at);
        if same_days.count(db).await? > 0 || !self.may_be_entered(db).await? {
            return Ok(());
        }

        let row = ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(self.data_id.clone()),
            starts_at: Set(starts_at),
            ends_at: Set(ends_at),
            seed: Set(new_seed()),
            status: Set(OPEN.to_string()),
            created_at: Set(now),
            ..<ActiveModel as Default>::default()
        };
        let opened = Entity::insert(row)
            .on_conflict_do_nothing_on([Column::GuildId, Column::StartsAt])
            .exec_without_returning(db)
            .await?;
        if matches!(opened, TryInsertResult::Inserted(1)) {
            tracing::info!(guild_id = %self.guild_id, %ends_at, "Tour de clan ouverte");
        }
        Ok(())
    }

    /// The clans enter by `/tower`: without the Tower, the week would be announced and
    /// closed to all.
    async fn may_be_entered(&self, db: &ADb) -> Result<bool, DbErr> {
        let clans = ServerClans::of_server(db, &self.guild_id).await?;
        if !clans.is_some_and(|clans| clans.clans_enabled) {
            return Ok(false);
        }
        let game = search!(game::Entity => GuildId eq self.data_id.clone());
        let Some(game) = game.first(db).await? else {
            return Ok(false);
        };
        let tower = PlayedTower::of_server(db, &self.guild_id).await?;
        Ok(tower.is_open(&game))
    }

    /// The week that has just opened, as long as nobody was told.
    // Bot: a single try, and not a word when the channel couldn't be written in.
    pub async fn to_announce(&self, db: &ADb) -> Result<Option<Week>, DbErr> {
        let now = now();
        let recently = now - ANNOUNCED_AGAIN_WITHIN;
        search!(Entity =>
            GuildId eq self.data_id.as_str(), Status eq OPEN, AnnouncedAt isnull,
            EndsAt gt now, CreatedAt gt recently, desc StartsAt)
        .first(db)
        .await
    }
}

pub async fn mark_announced(db: &ADb, week: &Week) -> Result<(), DbErr> {
    Entity::update_many()
        .col_expr(Column::AnnouncedAt, Expr::value(now()))
        .filter(Column::Id.eq(week.id.as_str()))
        .exec(db)
        .await?;
    Ok(())
}

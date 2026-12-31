//! The next raid: planned up to a week ahead, then opened at its hour.
use runique::chrono::TimeDelta;
use runique::prelude::{serde_json::json, *};
use runique::sea_orm::{DatabaseTransaction, TransactionTrait};

use super::RESOLVED;
use crate::raids::{
    assaults::planned_raid,
    raid_boss_changes::{boss_to_come, write_missing},
    raid_spells,
    raid_start::{OPEN, SCHEDULED, frozen_settings},
};
use base_database::db::now;
use base_scheduling::calendar::Rhythm;
use entities_games::{
    economy_config::{Column as Setting, Entity as AllSettings, Model as Settings},
    rpg_raid::{ActiveModel, Column, Entity, Model as Raid},
};
use guild_members::member_file::member_profile::reading_zone;

/// Making a raid, planned or started by hand.
pub trait Raising {
    /// Holds the raids of the server until the transaction ends: two made at once would pay
    /// the rewards of the week twice.
    fn hold_raids(
        &self,
        transaction: &DatabaseTransaction,
    ) -> impl Future<Output = Result<(), DbErr>> + Send;

    /// Writes a raid over `window`, against the boss chosen or drawn. `None` when the server
    /// has none left.
    fn new_raid(
        &self,
        transaction: &DatabaseTransaction,
        window: ActiveModel,
    ) -> impl Future<Output = Result<Option<Raid>, DbErr>> + Send;
}

impl Raising for Settings {
    async fn hold_raids(&self, transaction: &DatabaseTransaction) -> Result<(), DbErr> {
        AllSettings::find()
            .filter(Setting::GuildId.eq(self.guild_id.as_str()))
            .select_only()
            .column(Setting::GuildId)
            .lock_exclusive()
            .into_tuple::<String>()
            .one(transaction)
            .await?;
        Ok(())
    }

    async fn new_raid(
        &self,
        transaction: &DatabaseTransaction,
        window: ActiveModel,
    ) -> Result<Option<Raid>, DbErr> {
        let Some(boss) = boss_to_come(transaction, self, None).await? else {
            return Ok(None);
        };
        let row = ActiveModel {
            guild_id: Set(self.guild_id.clone()),
            boss_id: Set(Some(boss.id)),
            boss_name: Set(boss.name),
            boss_emoji: Set(boss.emoji),
            boss_level: Set(boss.level),
            boss_attack: Set(boss.attack),
            boss_defense: Set(boss.defense),
            boss_speed: Set(boss.speed),
            boss_spells: Set(json!(raid_spells::of_boss(&boss.spells))),
            ..window
        };
        row.insert(transaction).await.map(Some)
    }
}

/// Opens the raid whose hour has come, by the settings of now: it may have been planned a
/// week ago. Without the automatic opening, it waits for the server to start it.
pub async fn open_due(db: &ADb, settings: &Settings) -> Result<(), DbErr> {
    if !settings.raid_auto_schedule {
        return Ok(());
    }
    let now = now();
    let next = planned_raid(db, &settings.guild_id).await?;
    let Some(next) = next.filter(|raid| raid.opens_at <= now) else {
        return Ok(());
    };
    // Gone by whole while the bot was stopped: nobody could fight it.
    let change = if next.closes_at <= now {
        ActiveModel {
            status: Set(RESOLVED.to_string()),
            resolved_at: Set(Some(now)),
            ..<ActiveModel as Default>::default()
        }
    } else {
        ActiveModel {
            status: Set(OPEN.to_string()),
            ..frozen_settings(settings)
        }
    };
    // Unless the dashboard just started it.
    Entity::update_many()
        .set(change)
        .filter(Column::Id.eq(next.id))
        .filter(Column::Status.eq(SCHEDULED))
        .exec(db)
        .await?;
    Ok(())
}

/// Plans the next raid, once none is under way nor waiting.
pub async fn plan_next(db: &ADb, settings: &Settings) -> Result<(), DbErr> {
    let data_id = settings.guild_id.as_str();
    if !settings.raid_auto_schedule || is_one_ahead(db, data_id).await? {
        return Ok(());
    }
    write_missing(db, data_id).await?;
    let weekly = Rhythm {
        is_monthly: false,
        weekday: Ord::clamp(settings.raid_weekday, 0, 6),
        month_day: 0,
        hour: Ord::clamp(settings.raid_hour, 0, 23),
    };
    let opens_at = weekly.next_after(now(), reading_zone(db, data_id, "").await?);
    let lasts = Ord::clamp(settings.raid_duration_hours, 1, 168);
    let window = ActiveModel {
        status: Set(SCHEDULED.to_string()),
        opens_at: Set(opens_at),
        closes_at: Set(opens_at + TimeDelta::hours(i64::from(lasts))),
        ..frozen_settings(settings)
    };

    let transaction = db.begin().await?;
    settings.hold_raids(&transaction).await?;
    // The dashboard may have started one meanwhile.
    if is_one_ahead(&transaction, data_id).await? {
        return Ok(());
    }
    if settings.new_raid(&transaction, window).await?.is_none() {
        tracing::warn!(
            data_id,
            "aucun boss de raid actif, planification impossible"
        );
        return Ok(());
    }
    transaction.commit().await
}

async fn is_one_ahead(db: &impl ConnectionTrait, data_id: &str) -> Result<bool, DbErr> {
    let ahead = search!(Entity => GuildId eq data_id, Status in [OPEN, SCHEDULED]);
    Ok(ahead.into_select().count(db).await? > 0)
}

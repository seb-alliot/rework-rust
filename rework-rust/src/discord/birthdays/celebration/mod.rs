//! What the bot does by itself every five minutes: the birthdays of the day, their
//! announcements, and the reminder of the day before.
mod announcing;
mod parties;
mod reminders;
mod rewards;

use runique::chrono::{TimeDelta, Timelike};
use runique::chrono_tz::Tz;
use runique::prelude::*;

use base_discord::{
    Refusal,
    requests::messages::{self, Message},
    server_content::channels,
};
use base_scheduling::time_zones::zone_of;
use discord_shared::failures::Failed;
use entities_community_life::{birthday_announcement as announcement, birthday_config as config};
use entities_servers::guild;
use guild_birthdays::announcement::{LONGEST_TEXT, in_parts};

/// An announcement takes wishes and gifts for a week.
const DAYS_OPEN: i64 = 7;

/// None of the steps holds the others back.
pub async fn pass(engine: &AEngine) -> Result<(), Failed> {
    let now = Utc::now();
    if let Err(failure) = parties::hold(engine, now).await {
        tracing::error!(%failure, "anniversaires du jour non fêtés");
    }
    if let Err(failure) = announcing::announce_waiting(engine, now).await {
        tracing::error!(%failure, "anniversaires non annoncés");
    }
    if let Err(failure) = reminders::remind(engine, now).await {
        tracing::error!(%failure, "rappels d'anniversaire non envoyés");
    }
    let opened_before = (now - TimeDelta::days(DAYS_OPEN)).naive_utc();
    announcement::Entity::delete_many()
        .filter(announcement::Column::CreatedAt.lt(opened_before))
        .exec(&engine.db)
        .await?;
    Ok(())
}

/// The clocks and the settings of the servers a step goes through, read together.
struct Known {
    zones: HashMap<String, Tz>,
    settings: HashMap<String, config::Model>,
}

impl Known {
    async fn of(db: &ADb, guild_ids: &[&str]) -> Result<Self, DbErr> {
        let zones = search!(guild::Entity => Id in (guild_ids))
            .into_select()
            .select_only()
            .columns([guild::Column::Id, guild::Column::Timezone])
            .into_tuple::<(String, String)>();
        let (zones, settings) = tokio::try_join!(
            zones.all(db),
            search!(config::Entity => GuildId in (guild_ids)).all(db),
        )?;
        let zones = zones
            .into_iter()
            .map(|(id, zone)| (id, zone_of(Some(&zone))));
        let settings = settings.into_iter().map(|row| (row.guild_id.clone(), row));
        Ok(Self {
            zones: zones.collect(),
            settings: settings.collect(),
        })
    }

    fn zone(&self, guild_id: &str) -> Tz {
        let zone = self.zones.get(guild_id).copied();
        zone.unwrap_or_else(|| zone_of(None))
    }

    /// The day and the hour the clocks of the server show.
    fn clock(&self, guild_id: &str, now: DateTime<Utc>) -> (NaiveDate, i32) {
        let there = now.with_timezone(&self.zone(guild_id));
        (there.date_naive(), there.hour() as i32)
    }

    fn settings(&self, guild_id: &str) -> Option<&config::Model> {
        self.settings.get(guild_id)
    }
}

/// What was filled in, nothing for an empty setting.
fn filled_in(setting: Option<&String>) -> Option<&str> {
    setting
        .map(String::as_str)
        .filter(|text| !text.trim().is_empty())
}

/// Tells the staff in their channel, in as many messages as it takes. Nobody is notified.
async fn tell_staff(guild_id: &str, channel_id: &str, text: &str) -> Result<(), Failed> {
    let found = channels::to_write_in(guild_id, channel_id).await;
    let Some(channel) = found.map_err(Refusal::from)? else {
        return Ok(());
    };
    for part in in_parts(text, LONGEST_TEXT) {
        messages::post_or_why(&channel.id, &Message::text(part)).await?;
    }
    Ok(())
}

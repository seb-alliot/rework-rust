//! The day before, at the hour of the announcements: the staff reads who is celebrated
//! tomorrow.
use runique::chrono::Datelike;
use runique::prelude::*;
use runique::sea_orm::Condition;

use super::{Known, filled_in, tell_staff};
use crate::BIRTHDAYS;
use base_database::db::now as this_instant;
use base_discord::{Refusal, server_content::server};
use discord_shared::{failures::Failed, language::said_with, servers};
use entities_community_life::{
    birthday_celebration as celebration, birthday_config as config, member_birthday as birthday,
};
use guild_birthdays::{announcement::mentions_of, dates::celebrated_on};
use guild_core::{language, network::data_server};

pub async fn remind(engine: &AEngine, now: DateTime<Utc>) -> Result<(), Failed> {
    let db = &engine.db;
    let guild_ids: Vec<String> = search!(config::Entity => ReminderChannelId not_null)
        .into_select()
        .select_only()
        .column(config::Column::GuildId)
        .into_tuple()
        .all(db)
        .await?;
    let served = guild_ids.iter().map(String::as_str);
    let served: Vec<&str> = served.filter(|id| servers::is_served_here(id)).collect();
    if served.is_empty() {
        return Ok(());
    }
    let known = Known::of(db, &served).await?;
    for settings in known.settings.values() {
        let guild_id = settings.guild_id.as_str();
        let (today, hour) = known.clock(guild_id, now);
        if hour < settings.announce_hour {
            continue;
        }
        if let Err(failure) = remind_on(engine, settings, today).await {
            tracing::warn!(%failure, guild_id, "rappel d'anniversaires non envoyé");
        }
    }
    Ok(())
}

async fn remind_on(
    engine: &AEngine,
    settings: &config::Model,
    today: NaiveDate,
) -> Result<(), Failed> {
    let (db, guild_id) = (&engine.db, settings.guild_id.as_str());
    let key = today.format("%Y-%m-%d").to_string();
    let Some(channel_id) = filled_in(settings.reminder_channel_id.as_ref()) else {
        return Ok(());
    };
    if settings.last_reminder_on.as_ref() == Some(&key)
        || !servers::runs(engine, guild_id, BIRTHDAYS).await?
    {
        return Ok(());
    }
    let found = server::server(guild_id).await.map_err(Refusal::from)?;
    if found.is_none() || !claim(db, guild_id, &key).await? {
        return Ok(());
    }
    let Some(tomorrow) = today.succ_opt() else {
        return Ok(());
    };
    let user_ids = celebrated_tomorrow(db, guild_id, tomorrow).await?;
    if user_ids.is_empty() {
        return Ok(());
    }
    let lang = language::spoken_on(db, guild_id).await;
    let user_ids: Vec<&str> = user_ids.iter().map(String::as_str).collect();
    let users = mentions_of(&user_ids, lang);
    let text = said_with(lang, "bday_reminder", &[("users", &users)]);
    tell_staff(guild_id, channel_id, &text).await
}

/// One reminder a day; `false` when it was sent already.
async fn claim(db: &ADb, guild_id: &str, key: &str) -> Result<bool, DbErr> {
    use config::Column::{GuildId, LastReminderOn, UpdatedAt};

    let claimed = config::Entity::update_many()
        .col_expr(LastReminderOn, Expr::value(key))
        .col_expr(UpdatedAt, Expr::value(this_instant()))
        .filter(GuildId.eq(guild_id))
        .filter(
            Condition::any()
                .add(LastReminderOn.is_null())
                .add(LastReminderOn.ne(key)),
        )
        .exec(db)
        .await?;
    Ok(claimed.rows_affected > 0)
}

/// Those on the server, and not celebrated yet that year: they may have moved their date.
/// Who Discord can't tell about stays, rather than being forgotten.
async fn celebrated_tomorrow(
    db: &ADb,
    guild_id: &str,
    tomorrow: NaiveDate,
) -> Result<Vec<String>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let mut user_ids: Vec<String> = birthday::Entity::find()
        .select_only()
        .column(birthday::Column::UserId)
        .filter(birthday::Column::GuildId.eq(data_id))
        .filter(celebrated_on(tomorrow))
        .into_tuple()
        .all(db)
        .await?;
    if user_ids.is_empty() {
        return Ok(user_ids);
    }
    let year = tomorrow.year();
    let done: HashSet<String> =
        search!(celebration::Entity => GuildId eq guild_id, Year eq year, UserId in (user_ids))
            .into_select()
            .select_only()
            .column(celebration::Column::UserId)
            .into_tuple::<String>()
            .all(db)
            .await?
            .into_iter()
            .collect();
    user_ids.retain(|user_id| !done.contains(user_id));

    let mut present = Vec::with_capacity(user_ids.len());
    for user_id in user_ids {
        let found = server::member(guild_id, &user_id).await;
        if found.is_ok_and(|member| member.is_none()) {
            continue;
        }
        present.push(user_id);
    }
    Ok(present)
}

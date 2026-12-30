//! The date a member gave for their birthday: only the day and the month, theirs to
//! change and to erase.
use runique::chrono::Datelike;
use runique::prelude::*;
use runique::sea_orm::{Condition, TransactionTrait};

use crate::sharing::servers_of;
use base_database::db::{create_or_change, now, set_if_present};
use entities_community_life::{birthday_config as config, member_birthday as birthday};
use guild_core::network::data_server;

/// Whether some year has this day: the 29th of February is one.
fn exists(day: i32, month: i32) -> bool {
    const LEAP_YEAR: i32 = 2000;
    let (Ok(day), Ok(month)) = (u32::try_from(day), u32::try_from(month)) else {
        return false;
    };
    NaiveDate::from_ymd_opt(LEAP_YEAR, month, day).is_some()
}

/// The dates celebrated on `day`: without a 29th of February, those born then are
/// celebrated on the 1st of March.
pub fn celebrated_on(day: NaiveDate) -> Condition {
    let written = |day: u32, month: u32| {
        Condition::all()
            .add(birthday::Column::Day.eq(day as i32))
            .add(birthday::Column::Month.eq(month as i32))
    };
    let stands_for_leap_day = (day.day(), day.month()) == (1, 3) && !day.leap_year();
    Condition::any()
        .add(written(day.day(), day.month()))
        .add_option(stands_for_leap_day.then(|| written(29, 2)))
}

pub async fn of_member(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
) -> Result<Option<birthday::Model>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    search!(birthday::Entity => GuildId eq data_id, UserId eq user_id)
        .first(db)
        .await
}

/// Saves the day and the month; `None` when no year has them. Without `agreed`, what
/// the member said of the calendar stays. Gives whether the calendar shows them.
pub async fn save(
    db: &ADb,
    guild_id: &str,
    user_id: &str,
    (day, month): (i32, i32),
    agreed: Option<bool>,
) -> Result<Option<bool>, DbErr> {
    if !exists(day, month) {
        return Ok(None);
    }
    let data_id = data_server(db, guild_id).await;
    let servers = servers_of(db, &data_id).await?;
    let transaction = db.begin().await?;
    let row = birthday::ActiveModel {
        guild_id: Set(data_id),
        user_id: Set(user_id.to_string()),
        day: Set(day),
        month: Set(month),
        show_in_calendar: set_if_present(agreed),
        ..Default::default()
    };
    let key = [birthday::Column::GuildId, birthday::Column::UserId];
    let saved = create_or_change(&transaction, row, &key).await?;
    draw_calendars_again(&transaction, &servers).await?;
    transaction.commit().await?;
    Ok(Some(saved.show_in_calendar))
}

/// `false` when the member had given no date.
pub async fn remove(db: &ADb, guild_id: &str, user_id: &str) -> Result<bool, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let servers = servers_of(db, &data_id).await?;
    erase(db, &data_id, &servers, user_id).await
}

/// [`remove`], for who knows which `servers` share the dates of `data_id`.
pub async fn erase(
    db: &ADb,
    data_id: &str,
    servers: &[String],
    user_id: &str,
) -> Result<bool, DbErr> {
    let transaction = db.begin().await?;
    let erased = birthday::Entity::delete_many()
        .filter(birthday::Column::GuildId.eq(data_id))
        .filter(birthday::Column::UserId.eq(user_id))
        .exec(&transaction)
        .await?;
    let is_erased = erased.rows_affected > 0;
    if is_erased {
        draw_calendars_again(&transaction, servers).await?;
    }
    transaction.commit().await?;
    Ok(is_erased)
}

/// Without its key, a calendar is drawn again at the next pass of the bot.
async fn draw_calendars_again<C: ConnectionTrait>(db: &C, servers: &[String]) -> Result<(), DbErr> {
    config::Entity::update_many()
        .col_expr(config::Column::CalendarKey, Expr::value(None::<String>))
        .col_expr(config::Column::UpdatedAt, Expr::value(now()))
        .filter(config::Column::GuildId.is_in(servers.iter().map(String::as_str)))
        .filter(config::Column::CalendarChannelId.is_not_null())
        .exec(db)
        .await?;
    Ok(())
}

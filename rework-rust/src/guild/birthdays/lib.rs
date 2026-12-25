//! `GET /birthdays`: how the birthdays are celebrated, and whose come soon.
//! Making the role, posting and drawing the calendar stay with the bot: all of it
//! happens on Discord.
mod answers;
pub mod formulaires;
mod routes;
pub mod settings_changes;

pub use answers::{BirthdaysAnswer, BirthdaysStats, ListedBirthday, ListedGift, ShownSignup};
use chrono::{Datelike, Months, NaiveDate, NaiveDateTime, NaiveTime};
pub use routes::routes;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;

use base::{
    common::{database::db::now, web::response::Failure},
    discord::{
        people::identities,
        rights::bot_rights::{self, BotRights},
        server_content::server::{self, Server},
    },
};
use entities_community_life::{birthday_config as config, member_birthday as birthday};
use entities_games::rpg_item as item;
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};
use guild_members::member_file::member_profile::reading_zone;

/// The module, and its section.
const BIRTHDAYS: &str = "birthdays";
const DAYS_AHEAD: i64 = 30;
/// The months whose sign-ups are counted, this one included.
const SIGNUP_MONTHS: u32 = 6;
const MOST_ITEMS: u64 = 500;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

fn settings(saved: Option<&config::Model>) -> Value {
    let Some(saved) = saved else {
        return json!({
            "channelId": null,
            "roleId": null,
            "message": null,
            "extraMessages": [],
            "groupMessage": null,
            "announceHour": 0,
            "embedEnabled": false,
            "embedColor": null,
            "imageUrl": null,
            "wishButton": true,
            "dmEnabled": false,
            "dmMessage": null,
            "reminderChannelId": null,
            "calendarChannelId": null,
            "giftCoins": 0,
            "giftXp": 0,
            "giftRoleId": null,
            "giftItemId": null,
            "memberGifts": false,
        });
    };
    json!({
        "channelId": saved.channel_id,
        "roleId": saved.role_id,
        "message": saved.message,
        "extraMessages": saved.extra_messages.as_deref().unwrap_or_default(),
        "groupMessage": saved.group_message,
        "announceHour": saved.announce_hour,
        "embedEnabled": saved.embed_enabled,
        "embedColor": saved.embed_color,
        "imageUrl": saved.image_url,
        "wishButton": saved.wish_button,
        "dmEnabled": saved.dm_enabled,
        "dmMessage": saved.dm_message,
        "reminderChannelId": saved.reminder_channel_id,
        "calendarChannelId": saved.calendar_channel_id,
        "giftCoins": saved.gift_coins,
        "giftXp": saved.gift_xp,
        "giftRoleId": saved.gift_role_id,
        "giftItemId": saved.gift_item_id,
        "memberGifts": saved.member_gifts,
    })
}

/// Whether the bot can give the birthday role; `None` without a role, or when
/// Discord doesn't tell about the server.
fn role_manageable(
    role_id: Option<&str>,
    server: Option<&Server>,
    bot: Option<&BotRights>,
) -> Option<bool> {
    let role_id = role_id.filter(|role_id| !role_id.is_empty())?;
    Some(bot?.can_give(server?, role_id))
}

/// The day a birthday is celebrated in `year`: the 29th of February becomes
/// the 1st of March when there is none.
fn celebrated(day: i32, month: i32, year: i32) -> Option<NaiveDate> {
    let (day, month) = (u32::try_from(day).ok()?, u32::try_from(month).ok()?);
    NaiveDate::from_ymd_opt(year, month, day).or_else(|| {
        let is_leap_day = (day, month) == (29, 2);
        NaiveDate::from_ymd_opt(year, 3, 1).filter(|_| is_leap_day)
    })
}

/// How many days before it is celebrated again, 0 today.
fn days_until(day: i32, month: i32, today: NaiveDate) -> Option<i64> {
    let this_year = celebrated(day, month, today.year())?;
    let next = if this_year < today {
        celebrated(day, month, today.year() + 1)?
    } else {
        this_year
    };
    Some((next - today).num_days())
}

/// The months to read for the next days. A leap day may be celebrated in
/// March.
fn months_ahead(today: NaiveDate) -> Vec<i32> {
    let next = |after: u32| (today.month0() + after) % 12 + 1;
    let mut months: Vec<i32> = (0..3).map(|after| next(after) as i32).collect();
    if months.contains(&3) && !months.contains(&2) {
        months.push(2);
    }
    months
}

/// The birthdays of the next days, the closest first: who, the day, the
/// month, and in how many days.
async fn upcoming(
    db: &ADb,
    data_id: &str,
    today: NaiveDate,
) -> Result<Vec<(String, i32, i32, i64)>, DbErr> {
    let saved: Vec<(String, i32, i32)> = birthday::Entity::find()
        .select_only()
        .columns([
            birthday::Column::UserId,
            birthday::Column::Day,
            birthday::Column::Month,
        ])
        .filter(birthday::Column::GuildId.eq(data_id))
        .filter(birthday::Column::Month.is_in(months_ahead(today)))
        .into_tuple()
        .all(db)
        .await?;
    let mut soon: Vec<(String, i32, i32, i64)> = saved
        .into_iter()
        .filter_map(|(user_id, day, month)| {
            let in_days = days_until(day, month, today).filter(|days| *days < DAYS_AHEAD)?;
            Some((user_id, day, month, in_days))
        })
        .collect();
    soon.sort_by_key(|(.., in_days)| *in_days);
    Ok(soon)
}

/// The first day of the month `ago` months before this one, in UTC.
fn first_of_month(ago: u32) -> Option<NaiveDate> {
    now()
        .date()
        .with_day(1)?
        .checked_sub_months(Months::new(ago))
}

/// How many signed up each of the last months, the oldest first.
async fn signups(db: &ADb, data_id: &str) -> Result<Vec<ShownSignup>, DbErr> {
    let Some(since) = first_of_month(SIGNUP_MONTHS - 1) else {
        return Ok(Vec::new());
    };
    let dates: Vec<NaiveDateTime> = birthday::Entity::find()
        .select_only()
        .column(birthday::Column::CreatedAt)
        .filter(birthday::Column::GuildId.eq(data_id))
        .filter(birthday::Column::CreatedAt.gte(since.and_time(NaiveTime::MIN)))
        .into_tuple()
        .all(db)
        .await?;
    let months = (0..SIGNUP_MONTHS).rev().filter_map(first_of_month);
    Ok(months
        .map(|month| {
            let is_of_month = |date: &&NaiveDateTime| {
                (date.year(), date.month()) == (month.year(), month.month())
            };
            ShownSignup {
                month: month.format("%Y-%m").to_string(),
                count: dates.iter().filter(is_of_month).count(),
            }
        })
        .collect())
}

/// How many saved their birthday, and how many of them accept to be shown.
/// The bot counts them in two readings.
async fn counts(db: &ADb, data_id: &str) -> Result<(i64, i64), DbErr> {
    let counted: Vec<(bool, i64)> = birthday::Entity::find()
        .select_only()
        .column(birthday::Column::ShowInCalendar)
        .column_as(birthday::Column::Id.count(), "members")
        .filter(birthday::Column::GuildId.eq(data_id))
        .group_by(birthday::Column::ShowInCalendar)
        .into_tuple()
        .all(db)
        .await?;
    let of = |shown: bool| {
        let line = counted.iter().find(|(is_shown, _)| *is_shown == shown);
        line.map_or(0, |(_, members)| *members)
    };
    Ok((of(true) + of(false), of(true)))
}

/// The items a birthday may give: those of the server and those the game ships
/// with.
fn may_be_given(data_id: &str) -> Condition {
    Condition::any()
        .add(item::Column::GuildId.is_null())
        .add(item::Column::GuildId.eq(data_id))
}

/// The items a birthday may give, by name.
async fn gifts(db: &ADb, data_id: &str) -> Result<Vec<ListedGift>, DbErr> {
    let items: Vec<(String, String, String)> = item::Entity::find()
        .select_only()
        .columns([item::Column::Id, item::Column::Name, item::Column::Emoji])
        .filter(may_be_given(data_id))
        .order_by_asc(item::Column::Name)
        .limit(MOST_ITEMS)
        .into_tuple()
        .all(db)
        .await?;
    Ok(items
        .iter()
        .map(|(id, name, emoji)| ListedGift {
            id: id.to_string(),
            name: name.to_string(),
            emoji: emoji.to_string(),
        })
        .collect())
}

/// `GET /birthdays`. The whole list of dates never leaves: only their number.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    Sections::to_see(db, &member, BIRTHDAYS).await?;
    let guild_id = member.guild_id.as_str();
    let data_id = data_server(db, guild_id).await;
    let today = Utc::now()
        .with_timezone(&reading_zone(db, guild_id, "").await?)
        .date_naive();

    let (saved, soon, (total, visible), signups, gifts) = tokio::try_join!(
        config::Entity::find_by_id(data_id.clone()).one(db),
        upcoming(db, &data_id, today),
        counts(db, &data_id),
        signups(db, &data_id),
        gifts(db, &data_id),
    )?;
    let user_ids = identities::once_each(soon.iter().map(|(user_id, ..)| user_id.as_str()));
    let (known, asked, bot) = tokio::join!(
        identities::of_members(db, guild_id, &user_ids, PICTURE),
        server::server(guild_id),
        bot_rights::on_server(guild_id),
    );
    let known = known?;
    let asked = asked.ok();
    let server = asked.as_deref().and_then(Option::as_ref);

    let role_id = saved.as_ref().and_then(|saved| saved.role_id.as_deref());
    let soon: Vec<_> = soon
        .iter()
        .map(|(user_id, day, month, in_days)| {
            let (name, picture) = identities::name_and_picture(&known, user_id);
            ListedBirthday {
                user_id,
                day: *day,
                month: *month,
                in_days: *in_days,
                display_name: name,
                avatar_url: picture,
            }
        })
        .collect();
    Ok(Json(BirthdaysAnswer {
        config: settings(saved.as_ref()),
        role_manageable: role_manageable(role_id, server, bot.as_ref()),
        total,
        gift_items: gifts,
        member_count: server.and_then(|server| server.member_count),
        stats: BirthdaysStats { signups, visible },
        upcoming: soon,
    })
    .into_response())
}

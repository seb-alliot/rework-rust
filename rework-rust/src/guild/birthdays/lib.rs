//! `GET /birthdays`: how the birthdays are celebrated, and whose come soon.
//! Drawing the calendar stays with the bot.
pub mod announcement;
mod answers;
pub mod dates;
pub mod formulaires;
mod gifts;
pub mod on_discord;
mod routes;
pub mod settings_changes;
pub mod sharing;

pub use answers::{
    BirthdaysAnswer, BirthdaysStats, ListedBirthday, ListedGift, ShownSettings, ShownSignup,
};
pub use routes::routes;
use runique::chrono::{Datelike, Months, NaiveDate, NaiveTime};
use runique::prelude::*;
use runique::sea_orm::{Condition, QueryTrait};
use sea_query::{Asterisk, Func};

use base_database::db::now;
use base_discord::{
    rights::bot_rights::{self, BotRights},
    server_content::server::{self, Server},
};
use base_discord_people::identities;
use base_scheduling::calendar::next_celebration;
use base_web::response::Failure;
use entities_community_life::{birthday_config as config, member_birthday as birthday};
use guild_core::{access::InGuild, features::sections::Sections, network::data_server};
use guild_members::member_file::member_profile::reading_zone;

/// The module, and its section.
const BIRTHDAYS: &str = "birthdays";
const DAYS_AHEAD: i64 = 30;
/// The months whose sign-ups are counted, this one included.
const SIGNUP_MONTHS: u32 = 6;
/// The size of the pictures, in pixels.
const PICTURE: u16 = 256;

fn settings(saved: Option<&config::Model>) -> ShownSettings<'_> {
    let Some(saved) = saved else {
        return ShownSettings {
            wish_button: true,
            ..Default::default()
        };
    };
    ShownSettings {
        channel_id: saved.channel_id.as_deref(),
        role_id: saved.role_id.as_deref(),
        message: saved.message.as_deref(),
        extra_messages: saved.extra_messages.as_deref().unwrap_or_default(),
        group_message: saved.group_message.as_deref(),
        announce_hour: saved.announce_hour,
        embed_enabled: saved.embed_enabled,
        embed_color: saved.embed_color.as_deref(),
        image_url: saved.image_url.as_deref(),
        wish_button: saved.wish_button,
        dm_enabled: saved.dm_enabled,
        dm_message: saved.dm_message.as_deref(),
        reminder_channel_id: saved.reminder_channel_id.as_deref(),
        calendar_channel_id: saved.calendar_channel_id.as_deref(),
        gift_coins: saved.gift_coins,
        gift_xp: saved.gift_xp,
        gift_xp_boost: saved.gift_xp_boost,
        gift_role_id: saved.gift_role_id.as_deref(),
        gift_item_id: saved.gift_item_id.as_deref(),
        member_gifts: saved.member_gifts,
    }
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

/// The birthdays that may be celebrated in the next days, month by month. A leap
/// day may be celebrated in March: it is always read.
fn days_ahead(today: NaiveDate) -> Condition {
    let of_month = |month: u32, first: u32, last: u32| {
        Condition::all()
            .add(birthday::Column::Month.eq(month as i32))
            .add(birthday::Column::Day.between(first as i32, last as i32))
    };
    let mut months: Vec<(u32, u32, u32)> = Vec::new();
    for day in today.iter_days().take(DAYS_AHEAD as usize) {
        match months.last_mut() {
            Some((month, _, last)) if *month == day.month() => *last = day.day(),
            _ => months.push((day.month(), day.day(), day.day())),
        }
    }
    months
        .into_iter()
        .fold(Condition::any(), |days, (month, first, last)| {
            days.add(of_month(month, first, last))
        })
        .add(of_month(2, 29, 29))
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
        .filter(days_ahead(today))
        .into_tuple()
        .all(db)
        .await?;
    let mut soon: Vec<(String, i32, i32, i64)> = saved
        .into_iter()
        .filter_map(|(user_id, day, month)| {
            let next = next_celebration(day, month, today)?;
            let in_days = Some((next - today).num_days()).filter(|days| *days < DAYS_AHEAD)?;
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
    let months = (0..SIGNUP_MONTHS).map(|after| since.checked_add_months(Months::new(after)));
    let months: Vec<NaiveDate> = months.flatten().collect();
    let start = since.and_time(NaiveTime::MIN);
    let mut counting = search!(birthday::Entity => GuildId eq data_id, CreatedAt gte start)
        .into_select()
        .select_only();
    // One count for each month, in a single reading.
    for (at, month) in months.iter().enumerate() {
        let end = month.checked_add_months(Months::new(1));
        let within = Condition::all()
            .add(birthday::Column::CreatedAt.gte(month.and_time(NaiveTime::MIN)))
            .add_option(
                end.map(|end| birthday::Column::CreatedAt.lt(end.and_time(NaiveTime::MIN))),
            );
        counting = counting.expr_as(
            Func::count(Expr::col(Asterisk)).filter(within),
            format!("month_{at}"),
        );
    }
    let counted = db.query_one(counting.as_query()).await?;
    months
        .iter()
        .enumerate()
        .map(|(at, month)| {
            let count = counted
                .as_ref()
                .map_or(Ok(0), |counted| counted.try_get_by_index::<i64>(at))?;
            Ok(ShownSignup {
                month: month.format("%Y-%m").to_string(),
                count: usize::try_from(count).unwrap_or(0),
            })
        })
        .collect()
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
        search!(config::Entity => GuildId eq guild_id).first(db),
        upcoming(db, &data_id, today),
        counts(db, &data_id),
        signups(db, &data_id),
        gifts::offered(db, guild_id),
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

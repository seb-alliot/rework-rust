//! `GET /analytics/commands/stats`: the commands used, by whom, how often
//! they fail and how long they take.
mod answers;

pub use answers::{
    CommandUseCount, DayOfCommands, ListedCommandUse, ListedCommandUser, ShownCommands,
    ShownCommandsTotals,
};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::Condition;
use sea_query::Func;

use crate::{
    Asked, enter_paid_analysis, identities_of, kept_or_read,
    reading::periods::{Range, day_of_key, days_between, each_day, key},
    rounded, share, small_curve, to_keep,
};
use base_web::response::Failure;
use entities_measures::{
    command_usage_daily_stat::{Column, Entity},
    dashboard_command_usage as older,
};
use guild_core::access::InGuild;

const KEPT_SECONDS: u64 = 300;
const MOST_COMMANDS: usize = 50;
const MOST_UNUSED: usize = 20;
const MOST_USERS: u64 = 15;

/// A command on a day: its name, the day, its uses, its errors, the
/// milliseconds it took.
type UsesOfDay = (String, String, i64, i64, i64);

/// The uses by day, the members of each command, those of all of them over the
/// period and over the one before, then who used the most, and how many
/// commands.
type Rows = (
    Vec<UsesOfDay>,
    Vec<(String, i64)>,
    Option<(i64, i64)>,
    Vec<(String, i64, i64)>,
);

#[derive(Default)]
struct Usage {
    uses: i64,
    errors: i64,
    milliseconds: i64,
    previous: i64,
    /// Whether it was used over the period, and not only before.
    is_used: bool,
    daily: Vec<i64>,
}

/// What each day and each command add up to.
struct Tally<'a> {
    daily: Vec<i64>,
    daily_before: Vec<i64>,
    commands: Vec<(&'a str, Usage)>,
}

impl<'a> Tally<'a> {
    fn of(by_day: &'a [UsesOfDay], range: &Range) -> Self {
        let days = usize::try_from(range.days).unwrap_or(0);
        let (mut daily, mut daily_before) = (vec![0_i64; days], vec![0_i64; days]);
        let mut commands: Vec<(&'a str, Usage)> = Vec::new();
        for (name, day, uses, errors, milliseconds) in by_day {
            let Some(day) = day_of_key(day) else {
                continue;
            };
            // The rows come command by command.
            if commands.last().is_none_or(|(last, _)| last != name) {
                let usage = Usage {
                    daily: vec![0; days],
                    ..Default::default()
                };
                commands.push((name, usage));
            }
            let Some((_, usage)) = commands.last_mut() else {
                continue;
            };
            let place_from = |first| usize::try_from(days_between(first, day) - 1).ok();
            if day < range.start {
                usage.previous += uses;
                if let Some(sum) =
                    place_from(range.previous_start).and_then(|place| daily_before.get_mut(place))
                {
                    *sum += uses;
                }
                continue;
            }
            usage.is_used = true;
            usage.uses += uses;
            usage.errors += errors;
            usage.milliseconds += milliseconds;
            if let Some(place) = place_from(range.start).filter(|place| *place < days) {
                usage.daily[place] += uses;
                daily[place] += uses;
            }
        }
        Self {
            daily,
            daily_before,
            commands,
        }
    }
}

/// The whole number of milliseconds a use takes; `None` without any.
fn average(milliseconds: i64, uses: i64) -> Option<i64> {
    (uses > 0).then(|| rounded(milliseconds as f64 / uses as f64) as i64)
}

/// `GET /analytics/commands/stats`, over the period asked.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let (start, end) = range.keys();
    let cache_key = format!("guild:{guild_id}:analytics:commands:{start}:{end}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let (by_day, users_of_each, users_of_all, first_users) =
            read_rows(db, guild_id, &range).await?;
        let Tally {
            daily,
            daily_before,
            mut commands,
        } = Tally::of(&by_day, &range);
        let uses: i64 = daily.iter().sum();
        let errors: i64 = commands.iter().map(|(_, usage)| usage.errors).sum();
        let milliseconds: i64 = commands.iter().map(|(_, usage)| usage.milliseconds).sum();
        let unused: Vec<&str> = commands
            .iter()
            .filter(|(_, usage)| !usage.is_used)
            .map(|(name, _)| *name)
            .take(MOST_UNUSED)
            .collect();
        commands.retain(|(_, usage)| usage.is_used);
        commands.sort_by_key(|(_, usage)| std::cmp::Reverse(usage.uses));

        let older_uses = if by_day.is_empty() {
            older_uses(&engine, guild_id).await?
        } else {
            None
        };
        let ids: Vec<&str> = first_users.iter().map(|(id, ..)| id.as_str()).collect();
        let names = identities_of(db, guild_id, &ids).await?;
        let users_of_each: HashMap<String, i64> = users_of_each.into_iter().collect();
        let (users_now, users_before) = users_of_all.unwrap_or_default();
        let listed: Vec<_> = commands
            .iter()
            .take(MOST_COMMANDS)
            .map(|(name, usage)| ListedCommandUse {
                name,
                uses: usage.uses,
                previous: usage.previous,
                users: *(users_of_each.get(*name).unwrap_or(&0)),
                share: share(usage.uses, uses).unwrap_or(0.0),
                error_rate: share(usage.errors, usage.uses),
                avg_ms: average(usage.milliseconds, usage.uses),
                spark: small_curve(&usage.daily),
            })
            .collect();
        let top_users: Vec<_> = first_users
            .iter()
            .map(|(user_id, uses, commands)| {
                let known = names.get(user_id);
                ListedCommandUser {
                    user_id,
                    name: known.map(|known| &known.name),
                    avatar_url: known.and_then(|known| known.avatar_url.as_ref()),
                    uses: *uses,
                    commands: *commands,
                }
            })
            .collect();
        let daily: Vec<_> = each_day(range.start, range.end)
            .into_iter()
            .zip(daily.iter().zip(&daily_before))
            .map(|(day, (uses, previous))| DayOfCommands {
                date_key: key(day),
                uses: *uses,
                previous: *previous,
            })
            .collect();
        to_keep(&ShownCommands {
            range: range.shown(),
            totals: ShownCommandsTotals {
                uses,
                previous_uses: daily_before.iter().sum::<i64>(),
                users: users_now,
                previous_users: users_before,
                commands: commands.len(),
                error_rate: share(errors, uses),
                avg_ms: average(milliseconds, uses),
            },
            daily,
            commands: listed,
            top_users,
            unused,
            all_time: older_uses,
        })
    })
    .await
}

async fn read_rows(db: &ADb, guild_id: &str, range: &Range) -> Result<Rows, DbErr> {
    let (start, end) = range.keys();
    let (first_before, last_before) = range.previous_keys();
    let used_since = |first: &str| {
        Entity::find()
            .select_only()
            .filter(Column::GuildId.eq(guild_id))
            .filter(Column::DateKey.gte(first))
            .filter(Column::DateKey.lte(end.as_str()))
    };
    // Both periods follow each other: one reading, added up by the
    // database, gives the days, the commands and their curves.
    let by_day = used_since(&first_before)
        .columns([Column::CommandName, Column::DateKey])
        .column_as(Column::Uses.sum(), "uses")
        .column_as(Column::Errors.sum(), "errors")
        .column_as(Column::TotalMs.sum(), "milliseconds")
        .group_by(Column::CommandName)
        .group_by(Column::DateKey)
        .order_by_asc(Column::CommandName)
        .into_tuple::<UsesOfDay>()
        .all(db);
    let users_of_each = used_since(&start)
        .column(Column::CommandName)
        .expr_as(Func::count_distinct(Expr::col(Column::UserId)), "users")
        .group_by(Column::CommandName)
        .into_tuple::<(String, i64)>()
        .all(db);
    let users = || Func::count_distinct(Expr::col(Column::UserId));
    let users_of_all = used_since(&first_before)
        .expr_as(
            users().filter(Condition::all().add(Column::DateKey.gte(start.as_str()))),
            "now",
        )
        .expr_as(
            users().filter(Condition::all().add(Column::DateKey.lte(last_before.as_str()))),
            "before",
        )
        .into_tuple::<(i64, i64)>()
        .one(db);
    let first_users = used_since(&start)
        .column(Column::UserId)
        .column_as(Column::Uses.sum(), "uses")
        .expr_as(
            Func::count_distinct(Expr::col(Column::CommandName)),
            "commands",
        )
        .group_by(Column::UserId)
        .order_by_desc(Column::Uses.sum())
        .order_by_asc(Column::UserId)
        .limit(MOST_USERS)
        .into_tuple::<(String, i64, i64)>()
        .all(db);
    tokio::try_join!(by_day, users_of_each, users_of_all, first_users)
}

/// The uses counted before they were by day, for a server without any since;
/// `None` when there are none.
async fn older_uses(
    engine: &AEngine,
    guild_id: &str,
) -> Result<Option<Vec<CommandUseCount>>, DbErr> {
    let uses: Vec<(String, i64)> = older::Entity::find()
        .select_only()
        .column(older::Column::CommandName)
        .column_as(older::Column::Count.sum(), "uses")
        .filter(older::Column::GuildId.eq(guild_id))
        .group_by(older::Column::CommandName)
        .order_by_desc(older::Column::Count.sum())
        .order_by_asc(older::Column::CommandName)
        .limit(MOST_COMMANDS as u64)
        .into_tuple()
        .all(&engine.db)
        .await?;
    let uses: Vec<_> = uses
        .into_iter()
        .map(|(name, count)| CommandUseCount { name, count })
        .collect();
    Ok((!uses.is_empty()).then_some(uses))
}

//! `GET /analytics/insights/growth`: how long those who leave had stayed,
//! how many newcomers go at once, and where the newcomers come from.
mod origins;

use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{Condition, ExprTrait, QueryTrait};
use sea_query::{Asterisk, Func, Query as Statement};

use crate::{
    Asked,
    activity::counters::rows,
    discord_server, enter_paid_analysis, kept_if, kept_or_read,
    reading::periods::{Range, ShownRange, days_long, each_day, key},
    share,
};
use base_web::response::Failure;
use entities_measures::{guild_invite as link, member_invite as invite};
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};
use origins::{ShownSource, Source, sources_of};

const KEPT_SECONDS: u64 = 600;
const MOST_ARRIVALS: u64 = 50_000;
/// The sources shown by name, the others together.
const SHOWN: usize = 5;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownGrowthSources {
    pub range: ShownRange,
    pub departures: ShownDepartures,
    pub quick_leave: ShownQuickLeave,
    pub sources: SourcesByDay,
}

#[derive(Serialize)]
pub struct SourcesByDay {
    pub dates: Vec<String>,
    pub groups: Vec<ShownSource>,
    pub other: Vec<i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownDepartures {
    pub total: i64,
    pub unknown_tenure: i64,
    pub by_tenure: [DeparturesAfter; 5],
}

/// The departures after a stay of a given length.
#[derive(Serialize)]
pub struct DeparturesAfter {
    pub key: &'static str,
    pub count: i64,
}

/// The arrivals of a day through one link: its code, who made it, the day, how
/// many came.
type Arrivals = (Option<String>, Option<String>, NaiveDate, i64);

/// `GET /analytics/insights/growth`, over the period asked.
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
    let cache_key = format!("guild:{guild_id}:analytics:insights:growth:{start}:{end}");
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let data_id = data_server(db, guild_id).await;
        let labels = link::Entity::find()
            .select_only()
            .columns([link::Column::Code, link::Column::SourceLabel])
            .filter(link::Column::GuildId.eq(guild_id))
            .filter(link::Column::SourceLabel.is_not_null())
            .filter(link::Column::SourceLabel.ne(""))
            .into_tuple::<(String, String)>()
            .all(db);
        let (departures, newcomers, arrivals, labels) = tokio::try_join!(
            departures(db, &data_id, &range),
            newcomers(db, &data_id, &range),
            arrivals_by_link(db, guild_id, &range),
            labels,
        )?;
        let labels: HashMap<String, String> = labels.into_iter().collect();
        let (server, answered) = discord_server(guild_id).await;
        let vanity = (*server)
            .as_ref()
            .and_then(|server| server.vanity_url_code.as_deref())
            .filter(|code| !code.is_empty());

        let days = each_day(range.start, range.end);
        let sources = sources_of(&arrivals, vanity, &labels, &range);
        let mut other = vec![0_i64; days.len()];
        for source in sources.iter().skip(SHOWN) {
            for (sum, count) in other.iter_mut().zip(&source.daily) {
                *sum += count;
            }
        }
        let groups = sources.into_iter().take(SHOWN).map(Source::shown).collect();
        let days: Vec<String> = days.into_iter().map(key).collect();
        let read = ShownGrowthSources {
            range: range.shown(),
            departures,
            quick_leave: newcomers,
            sources: SourcesByDay {
                dates: days,
                groups,
                other,
            },
        };
        kept_if(&read, answered)
    })
    .await
}

async fn arrivals_by_link(db: &ADb, guild_id: &str, range: &Range) -> Result<Vec<Arrivals>, DbErr> {
    let (from, over) = range.instants();
    let read = invite::Entity::find()
        .select_only()
        .columns([
            invite::Column::InviteCode,
            invite::Column::InviterTag,
            invite::Column::JoinedAt,
        ])
        .filter(invite::Column::GuildId.eq(guild_id))
        .filter(invite::Column::JoinedAt.gte(from))
        .filter(invite::Column::JoinedAt.lt(over))
        .limit(MOST_ARRIVALS)
        .into_query();
    // Counted by the database: the arrivals of a day through one link make
    // a single row.
    let of_arrival = |column: invite::Column| Expr::col(("arrival", column));
    let arrivals = Statement::select()
        .expr(of_arrival(invite::Column::InviteCode))
        .expr(of_arrival(invite::Column::InviterTag))
        .expr_as(
            of_arrival(invite::Column::JoinedAt).cast_as("date"),
            "arrival_day",
        )
        .expr_as(Func::count(Expr::col(Asterisk)), "came")
        .from_subquery(read, "arrival")
        .group_by_columns([
            ("arrival", invite::Column::InviteCode),
            ("arrival", invite::Column::InviterTag),
        ])
        .group_by_col("arrival_day")
        .to_owned();
    rows(db, &arrivals).await
}

/// How long a member stayed, for those whose arrival is known.
fn stayed() -> Expr {
    Expr::col(profile::Column::GuildLeftAt).sub(Expr::col(profile::Column::GuildJoinedAt))
}

/// The departures of the period, by how long the member had stayed.
async fn departures(db: &ADb, data_id: &str, range: &Range) -> Result<ShownDepartures, DbErr> {
    let (from, over) = range.instants();
    let count = || Func::count(Expr::col(Asterisk));
    let within = |days: i64| count().filter(Condition::all().add(stayed().lt(days_long(days))));
    let counts: Option<(i64, i64, i64, i64, i64, i64)> = profile::Entity::find()
        .select_only()
        .expr_as(within(1), "a_day")
        .expr_as(within(7), "a_week")
        .expr_as(within(30), "a_month")
        .expr_as(within(180), "six_months")
        .column_as(profile::Column::GuildJoinedAt.count(), "known")
        .expr_as(count(), "departures")
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::IsBot.eq(false))
        .filter(profile::Column::GuildLeftAt.gte(from))
        .filter(profile::Column::GuildLeftAt.lt(over))
        .into_tuple()
        .one(db)
        .await?;
    // Each count holds the shorter ones: the difference is the bracket.
    let (a_day, a_week, a_month, six_months, known, all) = counts.unwrap_or_default();
    let by_tenure = [
        ("under1d", a_day),
        ("under7d", a_week - a_day),
        ("under30d", a_month - a_week),
        ("under180d", six_months - a_month),
        ("over180d", known - six_months),
    ];
    Ok(ShownDepartures {
        total: all,
        unknown_tenure: all - known,
        by_tenure: by_tenure.map(|(key, count)| DeparturesAfter { key, count }),
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownQuickLeave {
    pub joined: i64,
    pub left24h: i64,
    pub rate: Option<f64>,
    pub previous_rate: Option<f64>,
}

/// The newcomers of the period, those gone within a day, and their share
/// against the period before: one reading of both, which follow each other.
async fn newcomers(db: &ADb, data_id: &str, range: &Range) -> Result<ShownQuickLeave, DbErr> {
    let (from, over) = range.instants();
    let (from_before, _) = range.previous_instants();
    let joined_at = profile::Column::GuildJoinedAt;
    let now = || Condition::all().add(joined_at.gte(from));
    let before = || Condition::all().add(joined_at.lt(from));
    let gone_at_once = || stayed().lt(days_long(1));
    let count = |of: Condition| Func::count(Expr::col(Asterisk)).filter(of);
    let counts: Option<(i64, i64, i64, i64)> = profile::Entity::find()
        .select_only()
        .expr_as(count(now()), "joined")
        .expr_as(count(now().add(gone_at_once())), "gone")
        .expr_as(count(before()), "joined_before")
        .expr_as(count(before().add(gone_at_once())), "gone_before")
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::IsBot.eq(false))
        .filter(joined_at.gte(from_before))
        .filter(joined_at.lt(over))
        .into_tuple()
        .one(db)
        .await?;
    let (joined, gone, joined_before, gone_before) = counts.unwrap_or_default();
    Ok(ShownQuickLeave {
        joined,
        left24h: gone,
        rate: share(gone, joined),
        previous_rate: share(gone_before, joined_before),
    })
}

//! `GET /analytics/insights/growth`: how long those who leave had stayed,
//! how many newcomers go at once, and where the newcomers come from.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};
use sea_orm::{Condition, ExprTrait};
use sea_query::{Asterisk, Func};

use crate::{
    Asked, discord_server, enter_paid_analysis, kept_if, kept_or_read,
    reading::periods::{Range, days_between, days_long, each_day, key},
    share,
};
use base::common::web::response::Failure;
use entities_measures::{guild_invite as link, member_invite as invite};
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};

const KEPT_SECONDS: u64 = 600;
const MOST_ARRIVALS: u64 = 50_000;
/// The sources shown by name, the others together.
const SHOWN: usize = 5;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownGrowthSources {
    pub range: Value,
    pub departures: Value,
    pub quick_leave: ShownQuickLeave,
    pub sources: SourcesByDay,
}

#[derive(Serialize)]
pub struct SourcesByDay {
    pub dates: Vec<String>,
    pub groups: Vec<Value>,
    pub other: Vec<i64>,
}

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
        let (from, over) = range.instants();
        let arrivals = invite::Entity::find()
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
            .into_tuple::<(Option<String>, Option<String>, NaiveDateTime)>()
            .all(db);
        let labels = link::Entity::find()
            .select_only()
            .columns([link::Column::Code, link::Column::SourceLabel])
            .filter(link::Column::GuildId.eq(guild_id))
            .into_tuple::<(String, Option<String>)>()
            .all(db);
        let (departures, newcomers, arrivals, labels) = tokio::try_join!(
            departures(db, &data_id, &range),
            newcomers(db, &data_id, &range),
            arrivals,
            labels,
        )?;
        let labels: HashMap<String, String> = labels
            .into_iter()
            .filter_map(|(code, label)| Some((code, label.filter(|label| !label.is_empty())?)))
            .collect();
        let (server, answered) = discord_server(guild_id).await;
        let vanity = (*server)
            .as_ref()
            .and_then(|server| server.vanity_url_code.as_deref())
            .filter(|code| !code.is_empty());

        let days = each_day(range.start, range.end);
        let mut sources: Vec<Source> = Vec::new();
        let mut place_of: HashMap<Origin, usize> = HashMap::new();
        for (code, inviter, joined_at) in &arrivals {
            let origin = Origin::of(code.as_deref(), inviter.as_deref(), vanity, &labels);
            let place = *place_of.entry(origin.clone()).or_insert_with(|| {
                sources.push(Source {
                    origin,
                    daily: vec![0; days.len()],
                });
                sources.len() - 1
            });
            let day = usize::try_from(days_between(range.start, joined_at.date()) - 1).ok();
            if let Some(point) = day.and_then(|day| sources[place].daily.get_mut(day)) {
                *point += 1;
            }
        }
        sources.sort_by(|a, b| {
            let by_total = b.total().cmp(&a.total());
            by_total.then_with(|| a.origin.cmp(&b.origin))
        });
        let mut other = vec![0_i64; days.len()];
        for source in sources.iter().skip(SHOWN) {
            for (sum, count) in other.iter_mut().zip(&source.daily) {
                *sum += count;
            }
        }
        let groups: Vec<_> = sources.iter().take(SHOWN).map(Source::shown).collect();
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

/// Where a newcomer comes from.
#[derive(Clone, PartialEq, Eq, PartialOrd, Ord, Hash)]
enum Origin {
    Unknown,
    /// The server's own invitation.
    Vanity(String),
    /// Invitations given the same name.
    Label(String),
    Code(String),
}

impl Origin {
    fn of(
        code: Option<&str>,
        inviter: Option<&str>,
        vanity: Option<&str>,
        labels: &HashMap<String, String>,
    ) -> Self {
        let Some(code) = code.filter(|code| !code.is_empty()) else {
            return Self::Unknown;
        };
        if vanity == Some(code) {
            return Self::Vanity(code.to_string());
        }
        if let Some(label) = labels.get(code) {
            return Self::Label(label.clone());
        }
        match inviter.filter(|tag| !tag.is_empty()) {
            Some(tag) => Self::Code(format!("{code} ({tag})")),
            None => Self::Code(code.to_string()),
        }
    }
}

struct Source {
    origin: Origin,
    daily: Vec<i64>,
}

impl Source {
    fn total(&self) -> i64 {
        self.daily.iter().sum()
    }

    fn shown(&self) -> Value {
        let (key, kind, label) = match &self.origin {
            Origin::Unknown => ("unknown".to_string(), "unknown", None),
            Origin::Vanity(code) => ("vanity".to_string(), "vanity", Some(code)),
            Origin::Label(label) => (format!("label:{label}"), "label", Some(label)),
            Origin::Code(code) => (format!("code:{code}"), "code", Some(code)),
        };
        json!({
            "key": key,
            "kind": kind,
            "label": label,
            "total": self.total(),
            "values": self.daily,
        })
    }
}

/// How long a member stayed, for those whose arrival is known.
fn stayed() -> Expr {
    Expr::col(profile::Column::GuildLeftAt).sub(Expr::col(profile::Column::GuildJoinedAt))
}

/// The departures of the period, by how long the member had stayed.
async fn departures(db: &ADb, data_id: &str, range: &Range) -> Result<Value, DbErr> {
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
    Ok(json!({
        "total": all,
        "unknownTenure": all - known,
        "byTenure": [
            { "key": "under1d", "count": a_day },
            { "key": "under7d", "count": a_week - a_day },
            { "key": "under30d", "count": a_month - a_week },
            { "key": "under180d", "count": six_months - a_month },
            { "key": "over180d", "count": known - six_months },
        ],
    }))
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

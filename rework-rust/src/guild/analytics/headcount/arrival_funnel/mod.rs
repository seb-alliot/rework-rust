//! `GET /analytics/audience/funnel`: how far the newcomers of the period went,
//! from their arrival to their first message, then still active a week and a
//! month later, all together and by where they come from.
mod steps;

use runique::sea_orm::{Condition, ExprTrait};
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::extension::postgres::PgFunc;

use crate::{
    Asked, discord_server, enter_paid_analysis, kept_if, kept_or_read,
    reading::{
        periods::{Range, ShownRange},
        scope::Scope,
    },
};
use base_web::response::Failure;
use entities_measures::{guild_invite as link, member_invite as invite};
use entities_servers::member_profile as profile;
use guild_core::{access::InGuild, network::data_server};
use steps::{Done, Steps};

const KEPT_SECONDS: u64 = 600;
const MOST_ARRIVALS: u64 = 20_000;
const SOURCES_SHOWN: usize = 12;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownFunnel<'a> {
    pub range: ShownRange,
    pub channel_ignored: bool,
    pub overall: Steps,
    pub by_source: Vec<ShownSourceSteps<'a>>,
}

#[derive(Serialize)]
pub struct ShownSourceSteps<'a> {
    pub key: &'a str,
    pub label: Option<&'a str>,
    pub kind: &'static str,
    #[serde(flatten)]
    pub steps: Steps,
}

type Arrival = (String, NaiveDateTime, Option<NaiveDateTime>);

/// Where a newcomer comes from.
#[derive(Clone)]
struct Source {
    key: String,
    label: Option<String>,
    kind: &'static str,
}

impl Source {
    fn unknown() -> Self {
        Self {
            key: "unknown".to_string(),
            label: None,
            kind: "unknown",
        }
    }

    fn of(
        code: Option<String>,
        inviter: Option<String>,
        vanity: Option<&str>,
        labels: &HashMap<String, String>,
    ) -> Self {
        let Some(code) = code.filter(|code| !code.is_empty()) else {
            return Self::unknown();
        };
        if vanity == Some(code.as_str()) {
            return Self {
                key: "vanity".to_string(),
                label: Some(code),
                kind: "vanity",
            };
        }
        if let Some(label) = labels.get(&code) {
            return Self {
                key: format!("label:{label}"),
                label: Some(label.clone()),
                kind: "label",
            };
        }
        let label = match inviter.filter(|tag| !tag.is_empty()) {
            Some(tag) => format!("{code} ({tag})"),
            None => code.clone(),
        };
        Self {
            key: format!("code:{code}"),
            label: Some(label),
            kind: "code",
        }
    }
}

/// `GET /analytics/audience/funnel`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_paid_analysis(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let range = Range::asked(&asked);
    let scope = Scope::asked(db, guild_id, &asked).await?;
    let cache_key = format!(
        "guild:{guild_id}:analytics:audience:funnel:{}",
        scope.cache_key(&range)
    );
    kept_or_read(&engine, &cache_key, KEPT_SECONDS, async {
        let arrivals = arrivals(db, guild_id, &range, &scope).await?;
        let ids: Vec<String> = arrivals.iter().map(|(id, ..)| id.clone()).collect();
        let (server, answered) = discord_server(guild_id).await;
        let vanity = (*server)
            .as_ref()
            .and_then(|server| server.vanity_url_code.as_deref())
            .filter(|code| !code.is_empty());
        let (done, sources) = tokio::try_join!(
            Done::by(db, guild_id, &range, &ids),
            sources_of(db, guild_id, vanity, &ids),
        )?;

        let mut groups: Vec<(Source, Vec<&Arrival>)> = Vec::new();
        let mut place_of: HashMap<String, usize> = HashMap::new();
        for arrival in &arrivals {
            let source = sources.get(&arrival.0).cloned();
            let source = source.unwrap_or_else(Source::unknown);
            let place = *place_of.entry(source.key.clone()).or_insert_with(|| {
                groups.push((source, Vec::new()));
                groups.len() - 1
            });
            groups[place].1.push(arrival);
        }
        groups.sort_by_key(|(_, arrivals)| std::cmp::Reverse(arrivals.len()));
        let shown = ShownFunnel {
            range: range.shown(),
            channel_ignored: scope.is_by_channel(),
            overall: done.steps(arrivals.iter()),
            by_source: groups
                .iter()
                .take(SOURCES_SHOWN)
                .map(|(source, arrivals)| ShownSourceSteps {
                    key: &source.key,
                    label: source.label.as_deref(),
                    kind: source.kind,
                    steps: done.steps(arrivals.iter().copied()),
                })
                .collect(),
        };
        kept_if(&shown, answered && scope.is_certain)
    })
    .await
}

async fn arrivals(
    db: &ADb,
    guild_id: &str,
    range: &Range,
    scope: &Scope,
) -> Result<Vec<Arrival>, DbErr> {
    let (from, over) = range.instants();
    search!(profile::Entity =>
        GuildId eq data_server(db, guild_id).await, IsBot eq false,
        GuildJoinedAt gte from, GuildJoinedAt lt over)
    .into_select()
    .filter(scope.of_members(Expr::col(profile::Column::UserId)))
    .select_only()
    .columns([
        profile::Column::UserId,
        profile::Column::GuildJoinedAt,
        profile::Column::GuildLeftAt,
    ])
    .limit(MOST_ARRIVALS)
    .into_tuple()
    .all(db)
    .await
}

/// The source of each newcomer, by the last invitation they came with.
async fn sources_of(
    db: &ADb,
    guild_id: &str,
    vanity: Option<&str>,
    ids: &[String],
) -> Result<HashMap<String, Source>, DbErr> {
    type Came = (String, Option<String>, Option<String>);
    if ids.is_empty() {
        return Ok(HashMap::new());
    }
    let labels = search!(link::Entity =>
        GuildId eq guild_id, SourceLabel not_null, SourceLabel ne "")
    .into_select()
    .select_only()
    .columns([link::Column::Code, link::Column::SourceLabel])
    .into_tuple::<(String, String)>()
    .all(db);
    let came = invite::Entity::find()
        .select_only()
        .columns([
            invite::Column::UserId,
            invite::Column::InviteCode,
            invite::Column::InviterTag,
        ])
        .filter(invite::Column::GuildId.eq(guild_id))
        .filter(among(Expr::col(invite::Column::UserId), ids))
        .order_by_desc(invite::Column::JoinedAt)
        .into_tuple::<Came>()
        .all(db);
    let (labels, came) = tokio::try_join!(labels, came)?;
    let labels: HashMap<String, String> = labels.into_iter().collect();
    let mut sources = HashMap::new();
    for (user_id, code, inviter) in came {
        sources
            .entry(user_id)
            .or_insert_with(|| Source::of(code, inviter, vanity, &labels));
    }
    Ok(sources)
}

/// The member is one of `ids`, sent as one value however many they are.
fn among(member: Expr, ids: &[String]) -> Condition {
    Condition::all().add(member.eq(PgFunc::any(Expr::val(ids.to_vec()))))
}

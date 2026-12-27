//! `/api/dashboard/guilds/{guild_id}/ghost-members`: how much of the community
//! still shows up. Each member is active, a spectator who only joins voice
//! channels or reacts, inactive, or too recently arrived to tell.
//!
//! Listing the members and kicking the inactive ones stay with the bot: both
//! need the members Discord gives it.
mod recount;
mod settings;

use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_measures::ghost_prune_run as run;
use entities_servers::member_profile as profile;
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
    network::data_server,
};
use recount::Status;
use settings::{Settings, ShownSettings};

pub use recount::recompute;
pub use settings::configure;

/// The module the page belongs to, and the section whose rights open it.
const ANALYTICS: &str = "analytics";

const MEMBERS: &str = "members";

const JOURNAL: &str = "Ghost Members";

/// The statuses, in the order the bot counts them.
const STATUSES: [Status; 4] = [
    Status::Active,
    Status::Spectator,
    Status::Inactive,
    Status::New,
];

const USUAL_RUNS: f64 = 20.0;

const MOST_RUNS: f64 = 100.0;

enum Doing {
    Reading,
    Writing,
}

/// Refuses a server where analytics is off, and a member the members section
/// doesn't let do it.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<(), Failure> {
    let rights = Sections::of(db, member, ANALYTICS).await?.rights(MEMBERS);
    if member.access.can_manage_settings() {
        return Ok(());
    }
    let (is_allowed, refusal) = match doing {
        Doing::Reading => (rights.can_view, sections::closed(MEMBERS)),
        Doing::Writing => (rights.can_configure, sections::admins_only()),
    };
    if is_allowed { Ok(()) } else { Err(refusal) }
}

/// The profiles of those still on the server, bots left out.
fn present(data_id: &str) -> Select<profile::Entity> {
    profile::Entity::find()
        .filter(profile::Column::GuildId.eq(data_id))
        .filter(profile::Column::IsBot.eq(false))
        .filter(profile::Column::GuildLeftAt.is_null())
}

#[derive(Serialize)]
struct DistributionAnswer<'a> {
    distribution: Distribution,
    config: ShownSettings<'a>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Distribution {
    counts: Counts,
    total: i64,
    last_computed_at: Option<IsoDate>,
}

/// How many members have each of [`STATUSES`], under its name.
#[derive(Serialize)]
#[serde(rename_all = "UPPERCASE")]
struct Counts {
    active: i64,
    spectator: i64,
    inactive: i64,
    new: i64,
}

impl From<[i64; 4]> for Counts {
    /// In the order of [`STATUSES`].
    fn from([active, spectator, inactive, new]: [i64; 4]) -> Self {
        Self {
            active,
            spectator,
            inactive,
            new,
        }
    }
}

/// `GET /ghost-members`: how many members have each status, as last computed,
/// and the settings.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let by_status = present(&data_id)
        .select_only()
        .column(profile::Column::GhostStatus)
        .column_as(profile::Column::Id.count(), "members")
        .group_by(profile::Column::GhostStatus)
        .into_tuple::<(Option<String>, i64)>()
        .all(db);
    let (by_status, settings) = tokio::try_join!(by_status, Settings::of(db, &data_id))?;

    // Those never classified count in the total only.
    let total: i64 = by_status.iter().map(|(_, members)| members).sum();
    let having = |status: Status| -> i64 {
        let named = by_status
            .iter()
            .filter(|(name, _)| name.as_deref() == Some(status.name()));
        named.map(|(_, members)| members).sum()
    };
    Ok(Json(DistributionAnswer {
        distribution: Distribution {
            counts: STATUSES.map(having).into(),
            total,
            last_computed_at: settings.last_computed_at,
        },
        config: settings.shown(&member.guild_id),
    })
    .into_response())
}

#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Asked {
    take: String,
}

#[derive(Serialize)]
pub struct RunsAnswer<'a> {
    pub runs: Vec<ListedRun<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedRun<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub executed_by_id: &'a str,
    pub executed_by_name: &'a str,
    pub status: &'a str,
    pub target_statuses: &'a [String],
    pub total_targeted: i32,
    pub success_count: i32,
    pub failure_count: i32,
    pub kicked_user_ids: &'a [String],
    pub failures: Option<&'a Value>,
    pub reason: Option<&'a str>,
    pub criteria: Option<&'a Value>,
    pub started_at: IsoDate,
    pub completed_at: Option<IsoDate>,
}

/// `GET /ghost-members/runs?take=`: the latest times inactive members were
/// kicked, and what came of it.
pub async fn read_runs(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member, Doing::Reading).await?;
    let sent = asked.take.trim().parse::<f64>().ok();
    let most = sent
        .filter(|most| most.is_finite() && *most != 0.0)
        .unwrap_or(USUAL_RUNS)
        .clamp(1.0, MOST_RUNS) as u64;
    // Each server of a network keeps its own.
    let runs = run::Entity::find()
        .filter(run::Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_desc(run::Column::StartedAt)
        .limit(most)
        .all(db)
        .await?;
    let runs: Vec<_> = runs
        .iter()
        .map(|run| ListedRun {
            id: &run.id,
            guild_id: &run.guild_id,
            executed_by_id: &run.executed_by_id,
            executed_by_name: &run.executed_by_name,
            status: &run.status,
            target_statuses: run.target_statuses.as_deref().unwrap_or_default(),
            total_targeted: run.total_targeted,
            success_count: run.success_count,
            failure_count: run.failure_count,
            kicked_user_ids: run.kicked_user_ids.as_deref().unwrap_or_default(),
            failures: run.failures.as_ref(),
            reason: run.reason.as_deref(),
            criteria: run.criteria.as_ref(),
            started_at: IsoDate(run.started_at),
            completed_at: run.completed_at.map(IsoDate),
        })
        .collect();
    Ok(Json(RunsAnswer { runs }).into_response())
}

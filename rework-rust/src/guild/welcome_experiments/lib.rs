//! `/api/dashboard/guilds/{guild_id}/welcome-experiments`: the A/B tests of
//! the welcome. A test gives each newcomer one of its versions of the welcome
//! message, then compares what became of them. One test runs at a time: two
//! on the same message would spoil each other.
//!
//! The bot gives the versions when members arrive; here the tests are
//! composed, started, stopped and read.
mod experiment_writes;
pub mod formulaires;
mod progress;
mod results;
mod routes;
mod statistics;
mod versions;

use std::collections::BTreeMap;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use base_web::response::Failure;
use base_writing::format::iso_date;
use entities_channels::{
    welcome_experiment as experiment, welcome_experiment_assignment as assignment,
};
use entities_servers::welcome_config;
use guild_core::{
    access::{Doing, InGuild},
    features::sections::{self, Sections},
    journal,
};

pub use self::results::read as read_results;
pub use experiment_writes::{change, create, remove};
pub use progress::{ship, start, stop};
pub use routes::routes;

/// The module, and its section.
const WELCOME: &str = "welcome_goodbye";

const DRAFT: &str = "DRAFT";

const RUNNING: &str = "RUNNING";

const STOPPED: &str = "STOPPED";

/// What a test can compare its versions on: who is still there after 1, 7 or
/// 30 days, or who wrote in their first week.
const METRICS: [&str; 4] = ["retained_d1", "retained_d7", "retained_d30", "activated_d7"];

const USUAL_METRIC: &str = "retained_d7";

const MOST_LISTED: u64 = 50;

/// Refuses a server where the module is off, and what the member may not do
/// there. Gives whether they may change the tests.
async fn enter(db: &ADb, member: &InGuild, doing: Doing) -> Result<bool, Failure> {
    let rights = Sections::of(db, member, WELCOME).await?.rights(WELCOME);
    let is_admin = member.access.can_manage_settings();
    if !is_admin {
        match doing {
            Doing::Reading if !rights.can_view => return Err(sections::closed(WELCOME)),
            Doing::Writing if !rights.can_configure => return Err(sections::admins_only()),
            Doing::Removing if !rights.can_delete => return Err(sections::admins_only()),
            _ => {}
        }
    }
    Ok(is_admin || rights.can_configure)
}

#[derive(Deserialize)]
pub struct ExperimentInPath {
    experiment_id: String,
}

/// The test `experiment_id` of the server.
async fn experiment_of<C: ConnectionTrait>(
    db: &C,
    guild_id: &str,
    experiment_id: &str,
) -> Result<experiment::Model, Failure> {
    experiment::Entity::find_by_id(experiment_id)
        .filter(experiment::Column::GuildId.eq(guild_id))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.welcome_test_not_found"))
}

/// `GET /welcome-experiments`: the tests, the latest first, each with how many
/// newcomers got each version, and the welcome as it is set today.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let can_edit = enter(db, &member, Doing::Reading).await?;
    let guild_id = member.guild_id.as_str();
    let experiments = experiment::Entity::find()
        .filter(experiment::Column::GuildId.eq(guild_id))
        .order_by_desc(experiment::Column::CreatedAt)
        .limit(MOST_LISTED)
        .all(db);
    let given = assignment::Entity::find()
        .select_only()
        .columns([
            assignment::Column::ExperimentId,
            assignment::Column::VariantKey,
        ])
        .column_as(assignment::Column::Id.count(), "given")
        .filter(assignment::Column::GuildId.eq(guild_id))
        .group_by(assignment::Column::ExperimentId)
        .group_by(assignment::Column::VariantKey)
        .into_tuple::<(String, String, i64)>()
        .all(db);
    let welcome = welcome_config::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            welcome_config::Column::WelcomeEnabled,
            welcome_config::Column::WelcomeChannelId,
            welcome_config::Column::WelcomeMessage,
            welcome_config::Column::WelcomeImageEnabled,
        ])
        .into_tuple::<(bool, Option<String>, String, bool)>()
        .one(db);
    let (experiments, given, welcome) = tokio::try_join!(experiments, given, welcome)?;

    let mut assigned: HashMap<&str, BTreeMap<&str, i64>> = HashMap::new();
    for (experiment_id, version, given) in &given {
        assigned
            .entry(experiment_id)
            .or_default()
            .insert(version, *given);
    }
    let experiments = experiments
        .iter()
        .map(|experiment| ListedExperiment {
            experiment: shown_experiment(experiment),
            assigned: assigned.remove(experiment.id.as_str()).unwrap_or_default(),
        })
        .collect();
    let (welcome_enabled, welcome_channel_id, welcome_message, welcome_image_enabled) =
        welcome.unwrap_or_default();
    Ok(Json(ExperimentsAnswer {
        experiments,
        welcome: CurrentWelcome {
            welcome_enabled,
            welcome_channel_id,
            welcome_message,
            welcome_image_enabled,
        },
        can_edit,
    })
    .into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ExperimentsAnswer<'a> {
    experiments: Vec<ListedExperiment<'a>>,
    welcome: CurrentWelcome,
    can_edit: bool,
}

/// The welcome as it is set today.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct CurrentWelcome {
    welcome_enabled: bool,
    welcome_channel_id: Option<String>,
    welcome_message: String,
    welcome_image_enabled: bool,
}

#[derive(Serialize)]
struct ListedExperiment<'a> {
    #[serde(flatten)]
    experiment: ShownExperiment<'a>,
    /// How many newcomers got each version.
    assigned: BTreeMap<&'a str, i64>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct ShownExperiment<'a> {
    id: &'a str,
    guild_id: &'a str,
    name: &'a str,
    hypothesis: Option<&'a str>,
    status: &'a str,
    primary_metric: &'a str,
    variants: &'a Value,
    winner_key: Option<&'a str>,
    started_at: Option<String>,
    stopped_at: Option<String>,
    created_by_id: &'a str,
    created_at: String,
    updated_at: String,
}

fn shown_experiment(experiment: &experiment::Model) -> ShownExperiment<'_> {
    ShownExperiment {
        id: &experiment.id,
        guild_id: &experiment.guild_id,
        name: &experiment.name,
        hypothesis: experiment.hypothesis.as_deref(),
        status: &experiment.status,
        primary_metric: &experiment.primary_metric,
        variants: &experiment.variants,
        winner_key: experiment.winner_key.as_deref(),
        started_at: experiment.started_at.as_ref().map(iso_date),
        stopped_at: experiment.stopped_at.as_ref().map(iso_date),
        created_by_id: &experiment.created_by_id,
        created_at: iso_date(&experiment.created_at),
        updated_at: iso_date(&experiment.updated_at),
    }
}

fn answer_ok() -> Response {
    Json(json!({ "ok": true })).into_response()
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// Writes in the server's journal. What was done stays done without it.
async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Accueil",
        action,
        details,
        kind: "Settings",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}

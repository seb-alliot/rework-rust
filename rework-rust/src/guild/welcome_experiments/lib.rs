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

use runique::{
    prelude::{
        serde_json::{Map, Value, json},
        *,
    },
    translation::t,
    utils::aliases::ADb,
};

use base::common::{web::response::Failure, writing::format::iso_date};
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
    let welcome = welcome_config::Entity::find_by_id(guild_id).one(db);
    let (experiments, given, welcome) = tokio::try_join!(experiments, given, welcome)?;

    let experiments: Vec<Value> = experiments
        .iter()
        .map(|experiment| {
            let assigned: Map<String, _> = given
                .iter()
                .filter(|(of, ..)| *of == experiment.id)
                .map(|(_, version, given)| (version.clone(), json!(given)))
                .collect();
            let mut shown = experiment_as_json(experiment);
            shown["assigned"] = Value::Object(assigned);
            shown
        })
        .collect();
    let welcome = welcome.map_or_else(
        || {
            json!({
                "welcomeEnabled": false,
                "welcomeChannelId": null,
                "welcomeMessage": "",
                "welcomeImageEnabled": false,
            })
        },
        |welcome| {
            json!({
                "welcomeEnabled": welcome.welcome_enabled,
                "welcomeChannelId": welcome.welcome_channel_id,
                "welcomeMessage": welcome.welcome_message,
                "welcomeImageEnabled": welcome.welcome_image_enabled,
            })
        },
    );
    let answer = json!({ "experiments": experiments, "welcome": welcome, "canEdit": can_edit });
    Ok(Json(answer).into_response())
}

fn experiment_as_json(experiment: &experiment::Model) -> Value {
    json!({
        "id": experiment.id,
        "guildId": experiment.guild_id,
        "name": experiment.name,
        "hypothesis": experiment.hypothesis,
        "status": experiment.status,
        "primaryMetric": experiment.primary_metric,
        "variants": experiment.variants,
        "winnerKey": experiment.winner_key,
        "startedAt": experiment.started_at.as_ref().map(iso_date),
        "stoppedAt": experiment.stopped_at.as_ref().map(iso_date),
        "createdById": experiment.created_by_id,
        "createdAt": iso_date(&experiment.created_at),
        "updatedAt": iso_date(&experiment.updated_at),
    })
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

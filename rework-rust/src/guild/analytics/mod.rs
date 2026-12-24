//! `/api/dashboard/guilds/{guild_id}/analytics`: what the readers of the
//! statistics keep there. The views they saved, the notes they put on the
//! curves, the alerts and the reports they asked for, and the questions the
//! free plan counts.
//!
//! Of the statistics themselves, those the database holds are answered here,
//! with the names Discord gives. The ones that need every member at once, with
//! their roles, their tag or their status, stay with the bot, which holds them
//! in memory.
pub mod activity_breakdown;
pub mod activity_by_hour;
pub mod activity_heatmap;
pub mod activity_rankings;
pub mod advanced;
pub mod alerts;
pub mod annotations;
pub mod category_sheet;
pub mod channel_health;
pub mod channel_tree;
pub mod climate;
pub mod commands;
pub mod concentration;
mod counters;
pub mod engagement;
pub mod filter_choices;
pub mod growth_and_retention;
pub mod growth_sources;
pub mod member_activity;
pub mod members_overview;
pub mod moderation_trends;
pub mod newcomer_cohorts;
pub mod period_comparison;
pub mod period_summary;
mod periods;
pub mod predictions;
pub mod pulse;
pub mod questions;
pub mod report_schedules;
pub mod response_times;
pub mod rising_words;
pub mod saved_views;
mod scope;
pub mod staff_response;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use crate::{
    cache::shared_with_bot::{keep, kept},
    common::{db::read_column, response::Failure},
    discord::{
        identities::{self, Identity},
        server::{self, Server},
    },
    entities::{guild, member_profile as profile},
    guild::{
        access::InGuild,
        features::{rights::Rights, sections::Sections},
        modules::plan::{FREE, plan_named},
        network::data_server,
    },
};

/// The width of the pictures beside the names.
const AVATAR_SIZE: u16 = 64;
/// The module, and its section.
const ANALYTICS: &str = "analytics";

/// The member's rights on the statistics. Refuses a server where they are
/// off, and a member whose role hides the section.
pub(in crate::guild) async fn enter(db: &ADb, member: &InGuild) -> Result<Rights, Failure> {
    let rights = Sections::of(db, member, ANALYTICS).await?.rights(ANALYTICS);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(rights)
    } else {
        let why = t("api.analytics_access_required");
        Err(Failure::refused(StatusCode::FORBIDDEN, &why))
    }
}

/// Whether the server is on the free plan, which reads the views and the
/// notes without writing them. A server the database doesn't know is.
async fn is_on_free_plan(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let plan: Option<String> =
        read_column::<guild::Entity, _>(db, guild::Column::Plan, (guild::Column::Id, guild_id))
            .await?;
    Ok(plan.is_none_or(|plan| plan_named(&plan) == FREE))
}

/// The page offers the paid plan when it reads `plan_required`.
fn paid_plan_only() -> Failure {
    Failure::Refused(
        StatusCode::PAYMENT_REQUIRED,
        json!({ "error": "plan_required", "message": t("api.analytics_paid_plan_only") }),
    )
}

/// What the address of a reading asks, by name.
type Asked = HashMap<String, String>;

/// The days the free plan reads back.
const FREE_DAYS: i64 = 7;
/// What narrows a reading: the free plan reads the whole server only.
const PAID_FILTERS: [&str; 8] = [
    "startDate",
    "endDate",
    "channel",
    "role",
    "excludeStaff",
    "channelType",
    "tag",
    "tenure",
];

/// Entry for a reading the free plan has too: there, the period is brought
/// back to `FREE_DAYS` and the filters are dropped, in `asked` itself.
async fn enter_to_read(db: &ADb, member: &InGuild, asked: &mut Asked) -> Result<(), Failure> {
    enter(db, member).await?;
    if is_on_free_plan(db, &member.guild_id).await? {
        // The routes read `period` or `days`: both are bounded.
        for name in ["period", "days"] {
            let days = asked
                .get(name)
                .and_then(|sent| periods::whole(sent))
                .filter(|days| *days > 0)
                .map_or(FREE_DAYS, |days| days.min(FREE_DAYS));
            asked.insert(name.to_string(), days.to_string());
        }
        for name in PAID_FILTERS {
            asked.remove(name);
        }
    }
    Ok(())
}

/// Entry for an analysis only the paid plans have.
async fn enter_paid_analysis(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter_to_write(db, member).await.map(|_| ())
}

/// Refuses a write on a server of the free plan.
async fn enter_to_write(db: &ADb, member: &InGuild) -> Result<Rights, Failure> {
    let rights = enter(db, member).await?;
    if is_on_free_plan(db, &member.guild_id).await? {
        return Err(paid_plan_only());
    }
    Ok(rights)
}

/// Entry for what only those who set the statistics up may write: alerts and
/// reports. Rights come before the plan, as in the bot.
async fn enter_to_configure(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = enter(db, member).await?;
    if !member.access.can_manage_settings() && !rights.can_configure {
        let why = t("api.admins_only");
        return Err(Failure::refused(StatusCode::FORBIDDEN, &why));
    }
    if is_on_free_plan(db, &member.guild_id).await? {
        return Err(paid_plan_only());
    }
    Ok(())
}

/// What a reading gives. Without Discord it lacks some names: it is served as
/// it is, but not kept.
struct Found {
    value: Value,
    is_whole: bool,
}

impl From<Value> for Found {
    fn from(value: Value) -> Self {
        Self {
            value,
            is_whole: true,
        }
    }
}

impl From<(Value, bool)> for Found {
    fn from((value, is_whole): (Value, bool)) -> Self {
        Self { value, is_whole }
    }
}

/// What is kept under `cache_key`, else what `read` finds, then kept for
/// `seconds` (the bot's `cache.wrap`, under the same keys).
async fn kept_or_read<F: Into<Found>>(
    engine: &AEngine,
    cache_key: &str,
    seconds: u64,
    read: impl Future<Output = Result<F, Failure>>,
) -> Result<Response, Failure> {
    if let Some(kept) = kept(engine, cache_key).await {
        return Ok(Json(kept).into_response());
    }
    let found: Found = read.await?.into();
    if found.is_whole {
        keep(engine, cache_key, &found.value, seconds).await;
    }
    Ok(Json(found.value).into_response())
}

/// The share of `whole` that `part` is, in percent with one decimal; `None`
/// of nothing.
fn share(part: i64, whole: i64) -> Option<f64> {
    (whole > 0).then(|| rounded(part as f64 / whole as f64 * 1000.0) / 10.0)
}

/// The middle value, between the two of the middle for an even count; `None`
/// without any.
fn median(mut values: Vec<f64>) -> Option<f64> {
    values.sort_by(f64::total_cmp);
    let middle = values.len() / 2;
    let upper = *values.get(middle)?;
    if values.len() % 2 == 1 {
        return Some(upper);
    }
    Some((values[middle - 1] + upper) / 2.0)
}

/// The points a small curve has at most.
const CURVE_POINTS: usize = 30;

/// A long curve brought back to thirty points, by adding up packs of days.
fn small_curve(values: &[i64]) -> Vec<i64> {
    let pack = values.len().div_ceil(CURVE_POINTS).max(1);
    values.chunks(pack).map(|days| days.iter().sum()).collect()
}

/// Who `user_ids` are: as the server knows them, else by the name of the
/// account their profile kept.
async fn who(
    db: &ADb,
    guild_id: &str,
    user_ids: &[&str],
) -> Result<HashMap<String, Identity>, DbErr> {
    let mut known = identities::of_members(db, guild_id, user_ids, AVATAR_SIZE).await?;
    let unknown: Vec<&str> = user_ids
        .iter()
        .copied()
        .filter(|id| !known.contains_key(*id))
        .collect();
    if unknown.is_empty() {
        return Ok(known);
    }
    let accounts = profile::Entity::find()
        .select_only()
        .columns([
            profile::Column::UserId,
            profile::Column::Username,
            profile::Column::AvatarUrl,
        ])
        .filter(profile::Column::GuildId.eq(data_server(db, guild_id).await))
        .filter(profile::Column::UserId.is_in(unknown))
        .filter(profile::Column::Username.is_not_null())
        .into_tuple::<(String, String, Option<String>)>()
        .all(db)
        .await?;
    for (user_id, name, avatar_url) in accounts {
        let avatar_url = avatar_url.map(|address| identities::resized(address, AVATAR_SIZE));
        known.insert(user_id, Identity { name, avatar_url });
    }
    Ok(known)
}

/// The same without those who left the server: the bot only names the members
/// still there.
async fn still_there(
    db: &ADb,
    guild_id: &str,
    user_ids: &[&str],
) -> Result<HashMap<String, Identity>, DbErr> {
    if user_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let gone: Vec<String> = profile::Entity::find()
        .select_only()
        .column(profile::Column::UserId)
        .filter(profile::Column::GuildId.eq(data_server(db, guild_id).await))
        .filter(profile::Column::UserId.is_in(user_ids.iter().copied()))
        .filter(profile::Column::GuildLeftAt.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    let there: Vec<&str> = user_ids
        .iter()
        .copied()
        .filter(|id| !gone.iter().any(|gone| gone == id))
        .collect();
    who(db, guild_id, &there).await
}

/// The server as Discord shows it, for the names of its channels and the
/// threads opened in them, and whether Discord answered. When it doesn't, the
/// statistics are given without those names, as the bot does.
async fn discord_server(guild_id: &str) -> (Arc<Option<Server>>, bool) {
    match server::server(guild_id).await {
        Ok(server) => (server, true),
        Err(_) => (Arc::new(None), false),
    }
}

/// A Discord identifier, 17 to 20 digits; `None` for anything else.
fn discord_id(sent: Option<&Value>) -> Option<String> {
    let id = sent?.as_str()?;
    let has_the_form =
        (17..=20).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_digit());
    has_the_form.then(|| id.to_string())
}

/// The first `most` Discord identifiers of a list, each once.
fn discord_ids(sent: Option<&Value>, most: usize) -> Vec<String> {
    let mut ids: Vec<String> = Vec::new();
    for one in sent.and_then(Value::as_array).into_iter().flatten() {
        if let Some(id) = discord_id(Some(one))
            && !ids.contains(&id)
        {
            ids.push(id);
        }
    }
    ids.truncate(most);
    ids
}

/// The whole number nearest to `number`, a half going up as in JavaScript.
fn rounded(number: f64) -> f64 {
    (number + 0.5).floor()
}

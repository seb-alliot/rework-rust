//! `GET /api/admin/analytics/modules`: whether servers that turned a module on
//! pay more often after their trial.
use runique::chrono::TimeDelta;
use runique::prelude::Serialize;
use runique::prelude::serde_json::json;
use runique::sea_orm::QueryTrait;
use runique::{prelude::*, utils::aliases::ADb};
use sea_query::{Expr, Func, SelectStatement};

use super::{Admin, percent};
use base_database::db::now;
use base_web::response::Failure;
use entities_measures::{
    guild_lifecycle as lifecycle,
    module_activation_stat::{Column, Entity},
};
use entities_servers::guild;

/// The names the bot counts its modules under (`KOTBO_MODULES`).
const MODULES: [&str; 36] = [
    "sanction",
    "ticket",
    "staffManagement",
    "staffLeadership",
    "recruitment",
    "event",
    "giveaway",
    "leveling",
    "autoMod",
    "codePolice",
    "bannedWords",
    "nicknameModeration",
    "translation",
    "news",
    "welcomeGoodbye",
    "autoResponse",
    "reactionRole",
    "suggestion",
    "profile",
    "invite",
    "dcDetection",
    "altAccount",
    "memberCase",
    "image",
    "transcript",
    "youtube",
    "twitch",
    "githubRelease",
    "tutoring",
    "digest",
    "tempVoice",
    "honeypot",
    "autoThread",
    "fun",
    "analytics",
    "dashboard",
];
const USED_DAYS: i64 = 30;
/// Under it, a share says nothing.
const SMALLEST_SAMPLE: i64 = 30;

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Module {
    pub module: &'static str,
    pub enabled_guilds: i64,
    pub activation_rate: f64,
    #[serde(rename = "usedLast30Days")]
    pub used_lately: i64,
    pub conversion_with_module: f64,
    pub conversion_without_module: f64,
    pub sample_count_with: i64,
    pub sample_count_without: i64,
    pub sample_too_low: bool,
}

/// The servers that tried a paid plan.
fn tried() -> Select<lifecycle::Entity> {
    search!(lifecycle::Entity => TrialStartedAt not_null).into_select()
}

fn converted() -> Select<lifecycle::Entity> {
    tried().filter(lifecycle::Column::TrialConvertedAt.is_not_null())
}

fn ids(servers: Select<lifecycle::Entity>) -> SelectStatement {
    servers
        .select_only()
        .column(lifecycle::Column::GuildId)
        .into_query()
}

/// The servers each module is on for, among those `rows` picks.
async fn servers_by_module(db: &ADb, rows: Select<Entity>) -> Result<HashMap<String, i64>, DbErr> {
    let counts: Vec<(String, i64)> = rows
        .select_only()
        .column(Column::ModuleName)
        .expr_as(Func::count_distinct(Expr::col(Column::GuildId)), "servers")
        .filter(Column::Enabled.eq(true))
        .filter(Column::GuildId.is_not_null())
        .group_by(Column::ModuleName)
        .into_tuple()
        .all(db)
        .await?;
    Ok(counts.into_iter().collect())
}

pub(super) async fn count(db: &ADb) -> Result<Vec<Module>, DbErr> {
    let lately = now() - TimeDelta::days(USED_DAYS);
    let (servers, tried_count, converted_count, enabled, used, with, with_converted) = tokio::try_join!(
        search!(guild::Entity).count(db),
        tried().count(db),
        converted().count(db),
        servers_by_module(db, Entity::find()),
        servers_by_module(db, search!(Entity => LastUsedAt gte lately).into_select()),
        servers_by_module(
            db,
            Entity::find().filter(Column::GuildId.in_subquery(ids(tried())))
        ),
        servers_by_module(
            db,
            Entity::find().filter(Column::GuildId.in_subquery(ids(converted())))
        ),
    )?;
    let (servers, tried_count, converted_count) =
        (servers as i64, tried_count as i64, converted_count as i64);

    let modules = MODULES.into_iter().map(|module| {
        let of = |counts: &HashMap<String, i64>| counts.get(module).copied().unwrap_or(0);
        let (with, with_converted) = (of(&with), of(&with_converted));
        let without = tried_count - with;
        Module {
            module,
            enabled_guilds: of(&enabled),
            activation_rate: percent(of(&enabled), servers),
            used_lately: of(&used),
            conversion_with_module: percent(with_converted, with),
            conversion_without_module: percent(converted_count - with_converted, without),
            sample_count_with: with,
            sample_count_without: without,
            sample_too_low: with.min(without) < SMALLEST_SAMPLE,
        }
    });
    Ok(modules.collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedAdoption<'a> {
    pub module: &'a str,
    pub free_adoption_rate: f64,
    pub paid_adoption_rate: f64,
    pub total_active: i64,
}

pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let modules = count(&engine.db).await?;
    let adoption: Vec<_> = modules
        .iter()
        .map(|module| ListedAdoption {
            module: module.module,
            free_adoption_rate: module.activation_rate,
            paid_adoption_rate: module.activation_rate,
            total_active: module.enabled_guilds,
        })
        .collect();
    Ok(Json(json!({
        "modules": modules,
        "moduleAdoption": adoption,
        "churnDropOffModules": [],
    }))
    .into_response())
}

//! `GET /api/dashboard/guilds/{guild_id}/modules/stats`: which modules were turned on,
//! how much they are used and how fast they answer.
mod ranking;

use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
};

use runique::chrono::TimeDelta;

use crate::access::InGuild;
use base_web::response::Failure;
use base_writing::{format::IsoDate, sent_values::leading_number};
use entities_measures::{
    module_activation_stat as activation, module_performance_stat as performance,
    module_usage_stat as usage,
};

pub use ranking::ranking;

use ranking::Rank;

/// The names the bot counts the modules under.
pub const COUNTED: [&str; 34] = [
    "sanction",
    "ticket",
    "staffManagement",
    "staffLeadership",
    "recruitment",
    "event",
    "giveaway",
    "leveling",
    "autoMod",
    "bannedWords",
    "nicknameModeration",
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

/// How far back is read when nothing says it.
pub const USUAL_DAYS: i64 = 30;

#[derive(Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Asked {
    module_name: Option<String>,
    start_date: Option<String>,
    end_date: Option<String>,
    period: Option<String>,
    summary: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Activation {
    pub module_name: String,
    pub enabled: bool,
    activated_at: Option<IsoDate>,
    deactivated_at: Option<IsoDate>,
    last_used_at: Option<IsoDate>,
    config: Option<Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Usage {
    guild_id: Option<String>,
    pub module_name: String,
    date_key: String,
    pub command_executions: i32,
    pub api_calls: i32,
    pub event_triggers: i32,
    pub total_usage: i32,
    unique_users: i32,
    action_breakdown: Option<Value>,
    top_users: Option<Value>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Speed {
    guild_id: Option<String>,
    pub module_name: String,
    date_key: String,
    pub avg_execution_time_ms: f64,
    max_execution_time_ms: f64,
    min_execution_time_ms: f64,
    pub total_executions: i32,
    pub error_count: i32,
    error_rate: f64,
    error_types: Option<Value>,
    success_count: i32,
    success_rate: f64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Measures {
    #[serde(flatten)]
    listed: Listed,
    activation: Vec<Activation>,
    usage: Vec<Usage>,
    performance: Vec<Speed>,
}

/// The names of the modules, or those used the most in a summary.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
enum Listed {
    Modules(&'static [&'static str]),
    TopModules(Vec<Rank>),
}

/// The days read, by their key `YYYY-MM-DD`.
pub struct Days {
    from: Option<String>,
    to: Option<String>,
}

impl Days {
    fn of(asked: &Asked) -> Self {
        let sent = |date: &Option<String>| date.clone().filter(|date| !date.is_empty());
        if let (Some(from), Some(to)) = (sent(&asked.start_date), sent(&asked.end_date)) {
            return Self {
                from: Some(from),
                to: Some(to),
            };
        }
        // A length that makes no sense reads every day.
        let days = match asked.period.as_deref() {
            None | Some("") => Some(USUAL_DAYS),
            Some(period) => leading_number(period).filter(|days| *days != 0),
        };
        Self::last(days)
    }

    /// The last `days`; every one of them without a number that makes sense.
    pub fn last(days: Option<i64>) -> Self {
        let first = days
            .and_then(TimeDelta::try_days)
            .and_then(|days| Utc::now().checked_sub_signed(days));
        Self {
            from: first.map(|day| day.format("%Y-%m-%d").to_string()),
            to: None,
        }
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path((_, module_id)): Path<(String, String)>,
    Query(mut asked): Query<Asked>,
) -> Result<Response, Failure> {
    // The only thing read under the address of a module.
    if module_id != "stats" {
        return Ok(StatusCode::NOT_FOUND.into_response());
    }
    let is_summary = asked.summary.as_deref() == Some("true");
    if is_summary {
        asked = Asked {
            period: asked.period,
            ..Asked::default()
        };
    }
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    let days = Days::of(&asked);
    let module = asked.module_name.filter(|name| !name.is_empty());
    let (activation, usage, performance) = tokio::try_join!(
        activations(db, guild_id),
        usages(db, guild_id, module.as_deref(), &days),
        speeds(db, guild_id, module.as_deref(), &days),
    )?;
    let listed = if is_summary {
        Listed::TopModules(ranking(&usage, &performance))
    } else {
        Listed::Modules(&COUNTED)
    };
    Ok(Json(Measures {
        listed,
        activation,
        usage,
        performance,
    })
    .into_response())
}

pub async fn activations(db: &ADb, guild_id: &str) -> Result<Vec<Activation>, DbErr> {
    let lines = search!(activation::Entity => GuildId eq guild_id, asc ModuleName)
        .all(db)
        .await?;
    let shown = lines.into_iter().map(|line| Activation {
        module_name: line.module_name,
        enabled: line.enabled,
        activated_at: line.activated_at.map(IsoDate),
        deactivated_at: line.deactivated_at.map(IsoDate),
        last_used_at: line.last_used_at.map(IsoDate),
        config: line.config,
    });
    Ok(shown.collect())
}

pub async fn usages(
    db: &ADb,
    guild_id: &str,
    module: Option<&str>,
    days: &Days,
) -> Result<Vec<Usage>, DbErr> {
    let mut lines = search!(usage::Entity => GuildId eq guild_id, desc DateKey, asc ModuleName);
    if let Some(module) = module {
        lines = lines.filter(usage::Column::ModuleName.eq(module));
    }
    if let Some(from) = &days.from {
        lines = lines.filter(usage::Column::DateKey.gte(from));
    }
    if let Some(to) = &days.to {
        lines = lines.filter(usage::Column::DateKey.lte(to));
    }
    let lines = lines.all(db).await?;
    let shown = lines.into_iter().map(|line| Usage {
        guild_id: line.guild_id,
        module_name: line.module_name,
        date_key: line.date_key,
        command_executions: line.command_executions,
        api_calls: line.api_calls,
        event_triggers: line.event_triggers,
        total_usage: line.command_executions + line.api_calls + line.event_triggers,
        unique_users: line.unique_users,
        action_breakdown: line.action_breakdown,
        top_users: line.top_users,
    });
    Ok(shown.collect())
}

pub async fn speeds(
    db: &ADb,
    guild_id: &str,
    module: Option<&str>,
    days: &Days,
) -> Result<Vec<Speed>, DbErr> {
    let mut lines =
        search!(performance::Entity => GuildId eq guild_id, desc DateKey, asc ModuleName);
    if let Some(module) = module {
        lines = lines.filter(performance::Column::ModuleName.eq(module));
    }
    if let Some(from) = &days.from {
        lines = lines.filter(performance::Column::DateKey.gte(from));
    }
    if let Some(to) = &days.to {
        lines = lines.filter(performance::Column::DateKey.lte(to));
    }
    let lines = lines.all(db).await?;
    let shown = lines.into_iter().map(|line| Speed {
        guild_id: line.guild_id,
        module_name: line.module_name,
        date_key: line.date_key,
        avg_execution_time_ms: line.avg_execution_time_ms,
        max_execution_time_ms: line.max_execution_time_ms,
        min_execution_time_ms: line.min_execution_time_ms,
        total_executions: line.total_executions,
        error_count: line.error_count,
        error_rate: line.error_rate,
        error_types: line.error_types,
        success_count: line.success_count,
        success_rate: line.success_rate,
    });
    Ok(shown.collect())
}

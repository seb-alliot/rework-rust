//! `/api/dashboard/guilds/{guild_id}/ai`: the keys of AI a server entrusts to Kotbo, and
//! the one each module uses. For the administrators only. A key is checked with its
//! provider, then sealed: it is never given again.
//!
//! `asking` is the way any module takes to have a model write, `assist` the help the
//! pages offer with it.
pub mod asking;
pub mod assist;
pub mod choices;
pub mod formulaires;
pub mod keys;
pub mod providers;
mod routes;

use std::collections::BTreeMap;

pub use routes::routes;
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base_database::db::read_column;
use base_settings::text as setting;
use base_web::response::Failure;
use choices::{Choices, KOTBO};
use entities_servers::guild;
use entities_settings::{guild_ai_key as key, guild_ai_usage as usage};
use guild_core::{
    access::InGuild,
    free_plan,
    journal::{self, Entry},
};
use providers::PROVIDERS;

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

fn bad_request(why: &str) -> Failure {
    refused(StatusCode::BAD_REQUEST, why)
}

/// Lets in the administrators: the gate of the server only keeps the others from writing.
fn enter(member: &InGuild) -> Result<(), Failure> {
    if member.access.can_manage_settings() {
        return Ok(());
    }
    Err(refused(StatusCode::FORBIDDEN, "api.dashboard_admins_only"))
}

/// Says in the journal what the member did.
async fn note(db: &ADb, member: &InGuild, action: &str) {
    let entry = Entry {
        module: "Dashboard",
        action,
        details: "",
        kind: "Settings",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedKey {
    pub id: String,
    pub label: String,
    pub provider: String,
    pub model: Option<String>,
    pub hourly_limit: i32,
    pub monthly_limit: i32,
    pub used_this_month: i32,
}

impl ListedKey {
    fn of(key: key::Model, used: &HashMap<String, i32>) -> Self {
        let count = used.get(&key.id).copied().unwrap_or_default();
        Self {
            // What is refused at the limit is counted too: no more than it is shown.
            used_this_month: match key.monthly_limit {
                0 => count,
                limit => count.min(limit),
            },
            id: key.id,
            label: key.label,
            provider: key.provider,
            model: key.model,
            hourly_limit: key.hourly_limit,
            monthly_limit: key.monthly_limit,
        }
    }
}

/// What the page shows; every write of the API answers with it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Overview {
    pub plan_ok: bool,
    /// Whether Kotbo has a key of its own to lend.
    pub kotbo_available: bool,
    pub kotbo_hourly_limits: BTreeMap<&'static str, u32>,
    pub kotbo_used: i32,
    pub providers: [&'static str; PROVIDERS.len()],
    pub modules: Choices,
    pub keys: Vec<ListedKey>,
}

impl Overview {
    pub async fn read(db: &ADb, member: &InGuild) -> Result<Self, Failure> {
        enter(member)?;
        let guild_id = member.guild_id.as_str();
        let month = Utc::now().format("%Y-%m").to_string();
        let (chosen, keys, used, is_free) = tokio::try_join!(
            read_column::<guild::Entity, serde_json::Value>(
                db,
                guild::Column::AiModules,
                (guild::Column::Id, guild_id)
            ),
            search!(key::Entity => GuildId eq guild_id, asc CreatedAt).all(db),
            search!(usage::Entity => GuildId eq guild_id, MonthKey eq month).all(db),
            free_plan::is_on(db, guild_id),
        )?;
        let used: HashMap<String, i32> = used
            .into_iter()
            .map(|usage| (usage.key_ref, usage.count))
            .collect();
        Ok(Self {
            plan_ok: !is_free,
            kotbo_available: setting("ANTHROPIC_API_KEY").is_some(),
            kotbo_hourly_limits: choices::MODULES
                .iter()
                .map(|module| (module.name, module.kotbo_hourly))
                .collect(),
            kotbo_used: used.get(KOTBO).copied().unwrap_or_default(),
            providers: PROVIDERS,
            modules: choices::read(chosen.as_ref()),
            keys: keys
                .into_iter()
                .map(|key| ListedKey::of(key, &used))
                .collect(),
        })
    }
}

/// `GET /ai`
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    answer(&engine.db, &member).await
}

async fn answer(db: &ADb, member: &InGuild) -> Result<Response, Failure> {
    Ok(Json(Overview::read(db, member).await?).into_response())
}

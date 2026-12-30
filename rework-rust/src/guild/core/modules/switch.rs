//! `PUT /api/dashboard/guilds/{guild_id}/modules/{module_id}`: turns a module on or off,
//! with those it needs or that need it.
use runique::sea_orm::ActiveValue::Unchanged;
use runique::{
    prelude::{serde_json::json, *},
    translation::{t, tf},
};

use super::{
    Module, dependents, find,
    plan::{PLAN_ON_SALE, opened_plan},
    requirements, written,
};
use crate::{
    access::InGuild,
    features::{self, sections},
    journal,
};
use base_bot::told::after_write::{MODULES_SWITCHED, WELLBEING_DISSOLUTION, tell_bot_about};
use base_discord::server_content::server::{self, Server};
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::{request::JsonBody, response::Failure};
use base_writing::format::iso_date;
use entities_support::wellbeing_config;

/// What a module is sent to be on.
pub const ON: &str = "active";
/// How long the cell that follows the members has to answer before it closes.
const BEFORE_CLOSING: Duration = Duration::from_secs(24 * 60 * 60);

/// What turning a module on or off changed.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Changed {
    pub module_key: String,
    pub enabled: bool,
    /// Turned on with it.
    pub enabled_requirements: Vec<&'static str>,
    /// Turned off with it.
    pub disabled_dependents: Vec<&'static str>,
    /// Written on, but closed by the plan of the server until it opens it: only the
    /// setup does so, with [`prepare`].
    pub prepared_only: bool,
}

impl Changed {
    /// Each module changed, with whether it runs now.
    fn states(&self) -> Vec<(&str, bool)> {
        let on = self.enabled_requirements.iter().map(|key| (*key, true));
        let off = self.disabled_dependents.iter().map(|key| (*key, false));
        on.chain([(self.module_key.as_str(), self.enabled)])
            .chain(off)
            .collect()
    }

    /// What followed the module, for the journal.
    fn cascade(&self) -> String {
        let on = self.enabled_requirements.iter();
        let on = on.map(|key| format!("{key} activé (dépendance)"));
        let off = self.disabled_dependents.iter();
        let off = off.map(|key| format!("{key} désactivé (dépendant)"));
        let all: Vec<String> = on.chain(off).collect();
        if all.is_empty() {
            return String::new();
        }
        format!(" En cascade : {}.", all.join(", "))
    }
}

pub enum Switched {
    Now(Changed),
    /// The module closes later, unless its cell cancels it.
    Later {
        module_key: &'static str,
        at: NaiveDateTime,
    },
}

#[derive(Deserialize)]
pub struct ModuleInPath {
    module_id: String,
}

pub async fn switch_module(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ModuleInPath { module_id }): Path<ModuleInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let status = body["status"].as_str().unwrap_or("inactive");
    match switch(&engine, &member, &module_id, status).await? {
        Switched::Now(changed) => {
            let mut answer = json!(changed);
            answer["ok"] = true.into();
            Ok(Json(answer).into_response())
        }
        Switched::Later { module_key, at } => {
            let answer = json!({
                "ok": true,
                "pending": true,
                "moduleKey": module_key,
                "dissolutionAt": iso_date(&at),
            });
            Ok((StatusCode::ACCEPTED, Json(answer)).into_response())
        }
    }
}

/// Turns the module `key` on when `status` is [`ON`], off otherwise, and writes it in
/// the journal.
pub async fn switch(
    engine: &AEngine,
    member: &InGuild,
    key: &str,
    status: &str,
) -> Result<Switched, Failure> {
    if !member.access.can_manage_settings() {
        return Err(sections::admins_only());
    }
    let db = &engine.db;
    let turned_on = status == ON;
    let action = "Mise à jour module";
    if !turned_on
        && let Some(module) = find(key).filter(|module| module.restricted)
        && let Some(at) = close_later(engine, member).await?
    {
        let at_text = iso_date(&at);
        let details = format!("Extinction demandée, effective le {at_text} sauf annulation.");
        journal::note_by_hand(db, member, &module.key, action, &details).await;
        forget_server_at_once(engine, &member.guild_id).await;
        let module_key = module.key.as_str();
        return Ok(Switched::Later { module_key, at });
    }
    let changed = change(engine, &member.guild_id, key, turned_on).await?;
    let details = format!("Statut changé vers {status}.{}", changed.cascade());
    journal::note_by_hand(db, member, &changed.module_key, action, &details).await;
    Ok(Switched::Now(changed))
}

/// Asks for the end of the cell that follows the members in confidence: it is told, and
/// has a day to cancel. `None` for a cell never set up: nothing to protect.
async fn close_later(engine: &AEngine, member: &InGuild) -> Result<Option<NaiveDateTime>, Failure> {
    let guild_id = member.guild_id.as_str();
    let session = &member.session;
    let server = server::server(guild_id).await?;
    let is_owner = |server: &Server| server.belongs_to(&session.user_id);
    if !(*server).as_ref().is_some_and(is_owner) {
        let why = t("api.module_owner_only");
        let code = Some("owner_only");
        return Err(Failure::refused_with(StatusCode::FORBIDDEN, &why, code));
    }
    let db = &engine.db;
    let cell = wellbeing_config::Entity::find_by_id(guild_id)
        .one(db)
        .await?;
    let Some(cell) = cell else {
        return Ok(None);
    };
    let usual = Utc::now().naive_utc() + BEFORE_CLOSING;
    let at = cell.dissolution_at.unwrap_or(usual);
    let changes = wellbeing_config::ActiveModel {
        guild_id: Unchanged(guild_id.to_string()),
        dissolution_at: Set(Some(at)),
        dissolution_by_id: Set(Some(session.user_id.clone())),
        dissolution_by_name: Set(Some(session.username.clone())),
        dissolution_kind: Set(Some("MODULE".to_string())),
        ..Default::default()
    };
    changes.update(db).await?;
    let about = json!({
        "stage": "dissolution_requested",
        "actorId": session.user_id,
        "expiresAt": iso_date(&at),
    });
    tell_bot_about(guild_id, WELLBEING_DISSOLUTION, about);
    Ok(Some(at))
}

/// Turns the module `key` on or off for whoever the caller let do it, without a line in
/// the journal: what a page that switches its own module writes there is its own.
pub async fn change(
    engine: &AEngine,
    guild_id: &str,
    key: &str,
    turned_on: bool,
) -> Result<Changed, Failure> {
    change_as(engine, guild_id, key, turned_on, false).await
}

/// Turns the module `key` on, or writes it on for the day the plan of the server opens
/// it: the setup prepares servers that haven't bought anything yet.
pub async fn prepare(engine: &AEngine, guild_id: &str, key: &str) -> Result<Changed, Failure> {
    change_as(engine, guild_id, key, true, true).await
}

async fn change_as(
    engine: &AEngine,
    guild_id: &str,
    key: &str,
    turned_on: bool,
    even_locked: bool,
) -> Result<Changed, Failure> {
    let db = &engine.db;
    let module = find(key);
    let key = module.map_or(key, |module| module.key.as_str());
    if let Some(module) = module.filter(|module| module.core) {
        let why = tf("api.module_core", &[module.key.as_str()]);
        let code = Some("core_module");
        return Err(Failure::refused_with(StatusCode::BAD_REQUEST, &why, code));
    }
    let Some((server, lines, running)) = features::of_server_named(db, guild_id).await? else {
        return Err(Failure::refused(
            StatusCode::NOT_FOUND,
            &t("api.guild_not_found"),
        ));
    };
    // A section that isn't a module can be hidden too, if the server has it.
    if module.is_none() && !lines.iter().any(|line| line.key == key) {
        let why = t("api.section_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    }
    let needed = module.map_or(&[][..], requirements);
    let mut prepared_only = false;
    if turned_on && let Some(module) = module {
        check_running(module, needed)?;
        match check_plan(module, needed, &server.plan) {
            Err(_) if even_locked => prepared_only = true,
            checked => checked?,
        }
    }
    let runs = |key: &&'static str| running.get(key) != Some(&false);
    let changed = Changed {
        module_key: key.to_string(),
        enabled: turned_on,
        enabled_requirements: needed
            .iter()
            .map(|module| module.key.as_str())
            .filter(|key| turned_on && !runs(key))
            .collect(),
        // Only those that run: turning the module on again must not bring back what
        // the server had turned off.
        disabled_dependents: dependents(key)
            .iter()
            .copied()
            .filter(|key| !turned_on && runs(key))
            .collect(),
        prepared_only,
    };
    let states = changed.states();
    written::write(db, guild_id, &states).await?;

    forget_server_at_once(engine, guild_id).await;
    tell_bot_about(guild_id, MODULES_SWITCHED, json!({ "turnedOn": turned_on }));
    written::count(db, guild_id, &states).await;
    Ok(changed)
}

/// Neither the module nor what it needs may be withdrawn: the bot would keep it off
/// whatever is written.
fn check_running(module: &Module, needed: &[&Module]) -> Result<(), Failure> {
    let mut all = [module].into_iter().chain(needed.iter().copied());
    if let Some(paused) = all.find(|module| module.paused && !module.core) {
        let why = tf("api.module_paused", &[paused.key.as_str()]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    Ok(())
}

/// Nor closed by the plan.
fn check_plan(module: &Module, needed: &[&Module], plan: &str) -> Result<(), Failure> {
    let mut all = [module].into_iter().chain(needed.iter().copied());
    let plan = opened_plan(plan);
    if let Some(locked) = all.find(|module| !module.is_in(plan)) {
        let why = json!({
            "error": tf("api.module_plan_locked", &[locked.key.as_str(), plan, PLAN_ON_SALE]),
            "code": "plan_locked",
            "moduleKey": locked.key,
            "currentPlan": plan,
            "requiredPlan": PLAN_ON_SALE,
        });
        return Err(Failure::Refused(StatusCode::PAYMENT_REQUIRED, why));
    }
    Ok(())
}

/// Writes here what the bot, asked by a page, answered it changed. An answer
/// that names nothing changed is that of a change put off until later.
pub async fn record_answer(
    engine: &AEngine,
    member: &InGuild,
    answer: serde_json::Value,
) -> Result<(), Failure> {
    #[derive(Deserialize)]
    #[serde(rename_all = "camelCase")]
    struct Answered {
        module_key: String,
        enabled: bool,
        #[serde(default)]
        enabled_requirements: Vec<String>,
        #[serde(default)]
        disabled_dependents: Vec<String>,
    }

    let Ok(answered) = serde_json::from_value::<Answered>(answer) else {
        return Ok(());
    };
    let on = answered.enabled_requirements.iter().map(|key| (key, true));
    let off = answered.disabled_dependents.iter().map(|key| (key, false));
    let states: Vec<(&str, bool)> = [(&answered.module_key, answered.enabled)]
        .into_iter()
        .chain(on)
        .chain(off)
        .map(|(key, enabled)| (key.as_str(), enabled))
        .collect();
    features::switch(&engine.db, &member.guild_id, &states).await?;
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(())
}

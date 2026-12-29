//! `/ai/modules`: what each module asks its AI with: the key of Kotbo, one of the server,
//! or nothing. Kept in the row of the server.
use std::collections::BTreeMap;

use runique::{
    prelude::{
        serde_json::{Map, Value},
        *,
    },
    sea_orm::{ActiveValue::Unchanged, DatabaseTransaction, QuerySelect, TransactionTrait},
    utils::aliases::ADb,
};

use super::{answer, bad_request, enter, keys, note, providers::ANTHROPIC};
use base_cache::shared_with_bot::forget_server_at_once;
use base_database::db::read_column;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values;
use entities_servers::guild::{ActiveModel, Column, Entity};
use guild_core::access::InGuild;

/// The key of Kotbo.
pub const KOTBO: &str = "kotbo";
/// No AI.
pub const OFF: &str = "off";

const TICKETS: &str = "tickets";
pub const ANALYTICS: &str = "analytics";
pub const MODERATION: &str = "moderation";
pub const MANAGEMENT: &str = "management";
pub const WRITING: &str = "writing";
const CHOSEN: &str = "Choix d’IA d’un module modifié";

pub struct Module {
    pub name: &'static str,
    /// What it uses until something is chosen. Those that send what is known of the
    /// members to the provider are off.
    usual: &'static str,
    /// How many times in an hour it may use the key of Kotbo.
    pub kotbo_hourly: u32,
}

const fn module(name: &'static str, usual: &'static str, kotbo_hourly: u32) -> Module {
    Module {
        name,
        usual,
        kotbo_hourly,
    }
}

pub const MODULES: [Module; 6] = [
    module(TICKETS, KOTBO, 30),
    module(ANALYTICS, OFF, 20),
    module("level_import", KOTBO, 20),
    module(MODERATION, OFF, 20),
    module(MANAGEMENT, OFF, 20),
    module(WRITING, KOTBO, 20),
];

/// By module: `kotbo`, `off`, or the id of a key of the server.
pub type Choices = BTreeMap<&'static str, String>;

pub(crate) fn read(saved: Option<&Value>) -> Choices {
    let chosen = |module: &Module| saved?.get(module.name)?.as_str().map(str::to_string);
    let choice = |module| chosen(module).unwrap_or_else(|| module.usual.to_string());
    MODULES
        .iter()
        .map(|module| (module.name, choice(module)))
        .collect()
}

/// The choices of the server `guild_id`; the usual ones when the database doesn't know it.
pub async fn of_server(db: &ADb, guild_id: &str) -> Result<Choices, DbErr> {
    let owner = (Column::Id, guild_id);
    let saved = read_column::<Entity, Value>(db, Column::AiModules, owner).await?;
    Ok(read(saved.as_ref()))
}

/// What the server chose for the module `name`: `OFF` for one that doesn't exist.
pub async fn of_module(db: &ADb, guild_id: &str, name: &str) -> Result<String, DbErr> {
    let choice = of_server(db, guild_id).await?.remove(name);
    Ok(choice.unwrap_or_else(|| OFF.to_string()))
}

/// How many times in an hour the module `name` may use the key of Kotbo.
pub(crate) fn kotbo_hourly(name: &str) -> u32 {
    let module = MODULES.iter().find(|module| module.name == name);
    module.map_or(0, |module| module.kotbo_hourly)
}

/// Changes what the server `guild_id` chose. Without a key of its own for the tickets,
/// their automatic answer may no longer run: Kotbo would pay for it.
pub(crate) async fn rewrite(
    transaction: &DatabaseTransaction,
    guild_id: &str,
    edit: impl FnOnce(&mut Map<String, Value>) + Send,
) -> Result<(), DbErr> {
    let saved = search!(Entity => Id eq guild_id)
        .into_select()
        .select_only()
        .column(Column::AiModules)
        .lock_exclusive()
        .into_tuple::<Value>()
        .one(transaction)
        .await?;
    let mut chosen = match saved {
        Some(Value::Object(chosen)) => chosen,
        _ => Map::new(),
    };
    edit(&mut chosen);
    let chosen = Value::Object(chosen);
    let tickets = read(Some(&chosen)).remove(TICKETS);
    let have_own_key = tickets.is_some_and(|choice| choice != KOTBO && choice != OFF);
    let changes = ActiveModel {
        id: Unchanged(guild_id.to_string()),
        ai_modules: Set(chosen),
        ticket_ai_auto_reply_enabled: if have_own_key { NotSet } else { Set(false) },
        ..<ActiveModel as Default>::default()
    };
    changes.update(transaction).await?;
    Ok(())
}

/// Has the module `name` use `choice`.
pub async fn choose(
    engine: &AEngine,
    member: &InGuild,
    name: &str,
    choice: &str,
) -> Result<(), Failure> {
    let db = &engine.db;
    let guild_id = member.guild_id.as_str();
    enter(member)?;
    if !MODULES.iter().any(|module| module.name == name) {
        return Err(bad_request("api.ai_module_unknown"));
    }
    if choice != KOTBO && choice != OFF {
        let key = keys::key_of(db, guild_id, choice).await?;
        if key.provider != ANTHROPIC && key.model.as_deref().is_none_or(str::is_empty) {
            return Err(bad_request("api.ai_model_needed"));
        }
    }
    let transaction = db.begin().await?;
    rewrite(&transaction, guild_id, |chosen| {
        chosen.insert(name.to_string(), choice.into());
    })
    .await?;
    transaction.commit().await?;
    forget_server_at_once(engine, guild_id).await;
    note(db, member, CHOSEN).await;
    Ok(())
}

/// `PUT /ai/modules`
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let [name, choice] = ["module", "choice"].map(|name| sent_values::text(sent.get(name)));
    choose(&engine, &member, name, choice).await?;
    answer(&engine.db, &member).await
}

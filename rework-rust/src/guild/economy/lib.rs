//! `/api/dashboard/guilds/{guild_id}/economy`: the game of the server, with
//! its coins, items and adventures.
//!
//! Here are the parts read from the database, with the names of the members,
//! and the writes that stay in it. The rules of the game are in `guild_rpg`.
//! The commands of the game stay with the bot, and so does the preview of a
//! floor of the Tower, which it draws.
pub mod adventure;
pub mod archipelago;
pub mod creatures;
pub mod fishing;
pub mod formulaires;
pub mod game_settings;
pub mod many_rows;
pub mod marketplace;
pub mod objects;
pub mod people;
pub mod public_page;
pub mod raids;
pub mod rewards;
mod routes;
pub mod shipped_content;
pub mod shop;
pub mod tower;

pub use forms_command_access::rules as command_rules;
pub use routes::routes;
use std::collections::BTreeMap;

use runique::{
    aliases::ADb,
    prelude::{AEngine, IntoResponse, Json, Response, Serialize, StatusCode, serde_json::Value},
    translation::{Lang, t},
};

use crate::formulaires::BotRefusal;
use base_redis::shared_with_bot::forget_server_at_once;
use base_web::response::Failure;
use guild_core::{access::InGuild, features::sections::Sections, journal, language};

/// The module, and its section.
const ECONOMY: &str = "economy";
const JOURNAL: &str = "Économie";

/// Refuses a server where the module is off, and a member whose role hides
/// the section: hiding it in the menu isn't enough. Writing is for
/// administrators, which the routes ask for with `InGuild`. The bot gives no
/// code with this refusal.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, ECONOMY).await?.rights(ECONOMY);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(())
    } else {
        let why = t("api.section_closed");
        Err(Failure::refused(StatusCode::FORBIDDEN, &why))
    }
}

async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    note_as(db, member, "Manuel", action, details).await;
}

/// The same, filed as `kind`.
async fn note_as(db: &ADb, member: &InGuild, kind: &str, action: &str, details: &str) {
    let entry = journal::Entry {
        module: JOURNAL,
        action,
        details,
        kind,
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}

/// `{ name: value }`, for the routes that answer with a single thing.
fn answer_of(name: &str, value: impl Serialize) -> Response {
    Json(BTreeMap::from([(name, value)])).into_response()
}

/// A whole row, and next to its columns what the page shows with it. No column has the name
/// of a field of `T`.
#[derive(Serialize)]
pub struct WithRow<T> {
    #[serde(flatten)]
    pub row: Value,
    #[serde(flatten)]
    pub more: T,
}

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// What follows a write of the game: its line in the journal, filed as `kind`,
/// and the bot reading the server again.
async fn record_write(engine: &AEngine, member: &InGuild, kind: &str, action: &str, details: &str) {
    note_as(&engine.db, member, kind, action, details).await;
    forget_server_at_once(engine, &member.guild_id).await;
}

/// A refusal in the words of the bot, in the language of the server, with
/// `values` in their places.
async fn refused_by_bot(
    db: &ADb,
    member: &InGuild,
    status: StatusCode,
    text: &str,
    values: &[(&str, &str)],
) -> Failure {
    let lang = language::chosen(db, &member.guild_id).await;
    Failure::refused(status, &in_words_of_bot(&lang, text, values))
}

/// A text of the bot, with `values` in their places.
fn in_words_of_bot(lang: &Lang, text: &str, values: &[(&str, &str)]) -> String {
    let mut said = lang.get(&format!("bot.{text}")).into_owned();
    for (name, value) in values {
        said = said.replace(&format!("{{{name}}}"), value);
    }
    said
}

/// The same for what a form refuses.
async fn refused_by_form(db: &ADb, member: &InGuild, refusal: &BotRefusal) -> Failure {
    let values: Vec<(&str, &str)> = refusal
        .values
        .iter()
        .map(|(name, value)| (*name, value.as_str()))
        .collect();
    refused_by_bot(db, member, StatusCode::BAD_REQUEST, refusal.text, &values).await
}

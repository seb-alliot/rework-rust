//! `/api/dashboard/guilds/{guild_id}/economy`: the game of the server, with
//! its coins, items and adventures.
//!
//! Here are the parts read from the database, with the names of the members,
//! and the writes that stay in it. What acts on Discord or runs the fights of
//! the game stays with the bot: starting a raid, trying the tower out,
//! drawing its preview.
pub mod adventure_changes;
pub mod adventure_events;
pub mod bestiary;
pub mod bestiary_export;
pub mod bestiary_import;
pub mod command_rules;
pub mod difficulty;
mod difficulty_scale;
pub mod dungeon_changes;
pub mod dungeon_first_clear;
pub mod dungeons;
pub mod fish;
pub mod fish_book_rewards;
pub mod fish_changes;
pub mod gambling;
pub mod guild_changes;
pub mod guilds;
pub mod inventories;
pub mod item_changes;
mod item_references;
pub mod items;
pub mod marketplace;
pub mod monster_changes;
mod monster_form;
pub mod player_changes;
pub mod players;
pub mod quests;
pub mod raid;
pub mod raid_boss_changes;
pub mod raid_spells;
pub mod recipe_changes;
pub mod recipes;
pub mod reset;
mod reward_checks;
pub mod rpg_channels;
pub mod settings;
pub mod settings_changes;
pub mod shop;
pub mod title_changes;
pub mod titles;
pub mod tower;

use runique::{
    prelude::{AEngine, StatusCode},
    translation::t,
    utils::aliases::ADb,
};

use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::response::Failure,
    guild::{access::InGuild, features::sections::Sections, journal, language},
};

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

fn refused(status: StatusCode, why: &str) -> Failure {
    Failure::refused(status, &t(why))
}

/// What follows a write of the game: its line in the journal, filed as `kind`,
/// and the bot reading the server again.
async fn written(engine: &AEngine, member: &InGuild, kind: &str, action: &str, details: &str) {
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
    let mut why = lang.get(&format!("bot.{text}")).into_owned();
    for (name, value) in values {
        why = why.replace(&format!("{{{name}}}"), value);
    }
    Failure::refused(status, &why)
}

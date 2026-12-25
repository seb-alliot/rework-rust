//! `/api/dashboard/guilds/{guild_id}/fun`: the small games played in the
//! channels of a server, and the anonymous confessions.
//!
//! A new riddle is posted in its channel: the bot draws and posts it.
pub mod confessions;
pub mod emoji_riddles;
pub mod formulaires;
pub mod restarts;
mod routes;
pub mod settings_changes;

pub use routes::routes;
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t, utils::aliases::ADb};

use base::common::web::response::Failure;
use entities_community_life::fun_game_state::{ActiveModel, Entity, Model};
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
    journal,
    network::data_server,
};

/// The module, and its section.
const FUN: &str = "fun";
/// The number to guess is between 1 and this.
const HIGHEST_NUMBER: u32 = 1000;

/// Refuses a server where the games are off, and a member whose role hides
/// the section: hiding it in the menu isn't enough.
async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, FUN).await?.rights(FUN);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(())
    } else {
        Err(sections::closed(FUN))
    }
}

/// A number to guess, drawn by the system; the middle one if it can't draw.
fn number_to_guess() -> i32 {
    let mut drawn = [0u8; 4];
    let drawn = match getrandom::fill(&mut drawn) {
        Ok(()) => u32::from_le_bytes(drawn) % HIGHEST_NUMBER,
        Err(_) => HIGHEST_NUMBER / 2,
    };
    (drawn + 1) as i32
}

/// Where the games of a server stand, started the first time they are read.
/// Two requests may start them at once: the second one changes nothing.
async fn games<C: ConnectionTrait>(db: &C, data_id: &str) -> Result<Model, DbErr> {
    if let Some(games) = Entity::find_by_id(data_id.to_string()).one(db).await? {
        return Ok(games);
    }
    Entity::insert_many([ActiveModel {
        guild_id: Set(data_id.to_string()),
        counting_current: Set(0),
        guess_number_target: Set(number_to_guess()),
        ..Default::default()
    }])
    .on_conflict_do_nothing()
    .exec_without_returning(db)
    .await?;
    Entity::find_by_id(data_id.to_string())
        .one(db)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("fun_game_states {data_id}")))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownSettings<'a> {
    pub fun_enabled: bool,
    pub fun_counting_channel_id: Option<&'a str>,
    pub fun_one_word_story_channel_id: Option<&'a str>,
    pub fun_guess_number_channel_id: Option<&'a str>,
    pub fun_word_chain_channel_id: Option<&'a str>,
    pub fun_emoji_riddle_channel_id: Option<&'a str>,
    pub fun_never_say_channel_id: Option<&'a str>,
    pub fun_emoji_only_channel_id: Option<&'a str>,
    pub fun_image_of_day_channel_id: Option<&'a str>,
    pub fun_confession_channel_id: Option<&'a str>,
    pub fun_confession_log_channel_id: Option<&'a str>,
    pub fun_confession_cooldown_seconds: i32,
    pub fun_punitive_mode: bool,
    pub fun_emoji_riddle_use_defaults: bool,
}

/// The channels and the rules of the games, set on the server itself.
fn settings(server: &guild::Model) -> ShownSettings<'_> {
    ShownSettings {
        fun_enabled: server.fun_enabled,
        fun_counting_channel_id: server.fun_counting_channel_id.as_deref(),
        fun_one_word_story_channel_id: server.fun_one_word_story_channel_id.as_deref(),
        fun_guess_number_channel_id: server.fun_guess_number_channel_id.as_deref(),
        fun_word_chain_channel_id: server.fun_word_chain_channel_id.as_deref(),
        fun_emoji_riddle_channel_id: server.fun_emoji_riddle_channel_id.as_deref(),
        fun_never_say_channel_id: server.fun_never_say_channel_id.as_deref(),
        fun_emoji_only_channel_id: server.fun_emoji_only_channel_id.as_deref(),
        fun_image_of_day_channel_id: server.fun_image_of_day_channel_id.as_deref(),
        fun_confession_channel_id: server.fun_confession_channel_id.as_deref(),
        fun_confession_log_channel_id: server.fun_confession_log_channel_id.as_deref(),
        fun_confession_cooldown_seconds: server.fun_confession_cooldown_seconds,
        fun_punitive_mode: server.fun_punitive_mode,
        fun_emoji_riddle_use_defaults: server.fun_emoji_riddle_use_defaults,
    }
}

/// Where each game stands, as the page shows it.
fn progress(games: &Model) -> Value {
    json!({
        "countingCurrent": games.counting_current,
        "countingLastUserId": games.counting_last_user_id,
        "oneWordStoryLastUserId": games.one_word_story_last_user_id,
        "guessNumberTarget": games.guess_number_target,
        "wordChainLastWord": games.word_chain_last_word,
        "wordChainLastUserId": games.word_chain_last_user_id,
        "emojiRiddleEmojis": games.emoji_riddle_emojis,
    })
}

async fn note(db: &ADb, member: &InGuild, action: &str, details: &str) {
    let entry = journal::Entry {
        module: "Fun",
        action,
        details,
        kind: "Manuel",
        channel_id: None,
    };
    journal::note(db, member, entry).await;
}

/// `GET /fun`: the channels of the games, set on the server itself, and
/// where each game stands.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let Some(server) = guild::Entity::find_by_id(member.guild_id.clone())
        .one(db)
        .await?
    else {
        let why = t("api.guild_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let data_id = data_server(db, &member.guild_id).await;
    let games = games(db, &data_id).await?;

    Ok(Json(json!({
        "config": settings(&server),
        "gameState": progress(&games),
    }))
    .into_response())
}

//! `/api/dashboard/guilds/{guild_id}/fun`: the small games played in the
//! channels of a server.
//!
//! A new riddle is posted in its channel.
pub mod emoji_riddles;
pub mod formulaires;
pub mod restarts;
mod routes;
pub mod settings_changes;

pub use routes::routes;
use runique::{
    prelude::{Serialize, *},
    sea_orm::DerivePartialModel,
    translation::t,
};

use base_database::server_part::ServerPart;
use base_web::response::Failure;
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
const HIGHEST_NUMBER: usize = 1000;
/// The games won that bring a reward, for each member. `discord_fun` counts them.
pub const REWARDS_PER_DAY: i32 = 5;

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

/// A number under `end`, drawn by the system; the middle one if it can't draw.
fn one_below(end: usize) -> usize {
    let mut drawn = [0u8; 4];
    match getrandom::fill(&mut drawn) {
        Ok(()) => u32::from_le_bytes(drawn) as usize % end.max(1),
        Err(_) => end / 2,
    }
}

pub fn number_to_guess() -> i32 {
    (one_below(HIGHEST_NUMBER) + 1) as i32
}

/// Where the games of a server stand, started the first time they are read.
/// Two readers may start them at once: the second one changes nothing.
pub async fn games<C: ConnectionTrait>(db: &C, data_id: &str) -> Result<Model, DbErr> {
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
    pub fun_punitive_mode: bool,
    pub fun_emoji_riddle_use_defaults: bool,
    pub fun_reward_coins: i32,
    pub fun_reward_xp: i32,
}

/// What a server's row says of its games, without its other columns.
#[derive(Deserialize, DerivePartialModel)]
#[serde(rename_all = "camelCase")]
#[sea_orm(entity = "guild::Entity")]
pub struct ServerGames {
    pub fun_enabled: bool,
    pub fun_counting_channel_id: Option<String>,
    pub fun_one_word_story_channel_id: Option<String>,
    pub fun_guess_number_channel_id: Option<String>,
    pub fun_word_chain_channel_id: Option<String>,
    pub fun_emoji_riddle_channel_id: Option<String>,
    pub fun_never_say_channel_id: Option<String>,
    pub fun_emoji_only_channel_id: Option<String>,
    pub fun_image_of_day_channel_id: Option<String>,
    pub fun_punitive_mode: bool,
    pub fun_emoji_riddle_use_defaults: bool,
    pub fun_reward_coins: i32,
    pub fun_reward_xp: i32,
}

impl ServerGames {
    /// Reads them; `None` for a server the database doesn't know.
    pub async fn read<C: ConnectionTrait>(db: &C, guild_id: &str) -> Result<Option<Self>, DbErr> {
        Self::of_server(db, guild_id).await
    }
}

/// The channels and the rules of the games, set on the server itself.
fn settings(server: &ServerGames) -> ShownSettings<'_> {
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
        fun_punitive_mode: server.fun_punitive_mode,
        fun_emoji_riddle_use_defaults: server.fun_emoji_riddle_use_defaults,
        fun_reward_coins: server.fun_reward_coins,
        fun_reward_xp: server.fun_reward_xp,
    }
}

/// Where each game stands, as the page shows it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct GameState<'a> {
    pub counting_current: i32,
    pub counting_last_user_id: Option<&'a str>,
    pub one_word_story_last_user_id: Option<&'a str>,
    pub one_word_story_text: &'a str,
    pub guess_number_target: i32,
    pub word_chain_last_word: Option<&'a str>,
    pub word_chain_last_user_id: Option<&'a str>,
    pub word_chain_length: i32,
    pub word_chain_record: i32,
    pub emoji_riddle_emojis: Option<&'a str>,
}

fn progress(games: &Model) -> GameState<'_> {
    GameState {
        counting_current: games.counting_current,
        counting_last_user_id: games.counting_last_user_id.as_deref(),
        one_word_story_last_user_id: games.one_word_story_last_user_id.as_deref(),
        one_word_story_text: &games.one_word_story_text,
        guess_number_target: games.guess_number_target,
        word_chain_last_word: games.word_chain_last_word.as_deref(),
        word_chain_last_user_id: games.word_chain_last_user_id.as_deref(),
        word_chain_length: games.word_chain_length,
        word_chain_record: games.word_chain_record,
        emoji_riddle_emojis: games.emoji_riddle_emojis.as_deref(),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct FunAnswer<'a> {
    pub config: ShownSettings<'a>,
    pub rewards_per_day: i32,
    pub game_state: GameState<'a>,
}

fn answer(server: &ServerGames, games: &Model) -> Response {
    let answer = FunAnswer {
        config: settings(server),
        rewards_per_day: REWARDS_PER_DAY,
        game_state: progress(games),
    };
    Json(answer).into_response()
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
    let Some(server) = ServerGames::read(db, &member.guild_id).await? else {
        let why = t("api.guild_not_found");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    let data_id = data_server(db, &member.guild_id).await;
    let games = games(db, &data_id).await?;

    Ok(answer(&server, &games))
}

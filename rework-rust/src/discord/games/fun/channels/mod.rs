//! The channels where a game is played: each message there is a move.
// Bot: funEvents.ts, funService.ts, imageOfDayService.ts.
mod counting;
mod counting_status;
mod emoji_only;
mod guess_number;
mod image_of_day;
mod never_say;
mod played;
mod riddle;
pub mod riddle_buttons;
mod story;
mod word_chain;
mod words;

use runique::{chrono_tz::Tz, prelude::*};
use twilight_model::gateway::event::Event;

pub use self::played::Played;
use base_database::{db::read_column, server_part::ServerPart};
use base_memory::short_memory::ShortMemory;
use base_redis::shared_with_bot::kept_as;
use base_scheduling::time_zones::zone_of;
use discord_shared::{checks::failures::Failed, module::Heard};
use entities_servers::guild;
use guild_fun::ServerGames;

/// How long the settings are believed without reading them again: this is asked at every
/// message.
const FRESH_FOR: Duration = Duration::from_secs(5);

/// The games of each server, `None` where they are off.
static GAMES: LazyLock<ShortMemory<Option<ServerGames>>> =
    LazyLock::new(|| ShortMemory::of_servers(FRESH_FOR));

/// The games of the server, up to a few seconds late; `None` where they are off.
pub async fn games_on(engine: &AEngine, guild_id: &str) -> Result<Arc<Option<ServerGames>>, DbErr> {
    let read = async {
        let kept = kept_as::<ServerGames>(engine, &format!("guild:{guild_id}:config")).await;
        let games = match kept {
            Some(games) => Some(games),
            None => ServerGames::of_server(&engine.db, guild_id).await?,
        };
        Ok(games.filter(|games| games.fun_enabled))
    };
    GAMES.recent(guild_id, read).await
}

/// The time zone the days of the server are counted in.
pub async fn zone_on(db: &ADb, guild_id: &str) -> Result<Tz, DbErr> {
    let owner = (guild::Column::Id, guild_id);
    let zone = read_column::<guild::Entity, String>(db, guild::Column::Timezone, owner).await?;
    Ok(zone_of(zone.as_deref()))
}

/// Plays the message in the game of its channel, if there is one.
pub async fn play(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::MessageCreate(message)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    if message.author.bot {
        return Ok(());
    }
    let games = games_on(&heard.engine, guild_id).await?;
    let Some(games) = games.as_ref() else {
        return Ok(());
    };
    let played = Played::new(&heard.engine, guild_id, message);
    let is_for = |channel: &Option<String>| channel.as_deref() == Some(&played.channel_id);

    if is_for(&games.fun_counting_channel_id) {
        counting::play(&played, games.fun_punitive_mode).await
    } else if is_for(&games.fun_one_word_story_channel_id) {
        story::play(&played).await
    } else if is_for(&games.fun_guess_number_channel_id) {
        guess_number::play(&played, games).await
    } else if is_for(&games.fun_word_chain_channel_id) {
        word_chain::play(&played, games.fun_punitive_mode).await
    } else if is_for(&games.fun_emoji_riddle_channel_id) {
        riddle::play(&played, games).await
    } else if is_for(&games.fun_never_say_channel_id) {
        never_say::play(&played).await
    } else if is_for(&games.fun_emoji_only_channel_id) {
        emoji_only::play(&played).await;
        Ok(())
    } else if is_for(&games.fun_image_of_day_channel_id) {
        image_of_day::play(&played).await
    } else {
        Ok(())
    }
}

/// Recalls the count when its last number was edited or deleted.
pub async fn watch_last_number(heard: &Heard) -> Result<(), Failed> {
    let Some(guild_id) = &heard.guild_id else {
        return Ok(());
    };
    let (channel_id, message_id, content) = match &heard.event {
        Event::MessageUpdate(message) => (
            message.channel_id,
            message.id,
            Some(message.content.as_str()),
        ),
        Event::MessageDelete(message) => (message.channel_id, message.id, None),
        _ => return Ok(()),
    };
    let games = games_on(&heard.engine, guild_id).await?;
    let counting = (*games).as_ref();
    let counting = counting.and_then(|games| games.fun_counting_channel_id.as_deref());
    let channel_id = channel_id.to_string();
    if counting != Some(&channel_id) {
        return Ok(());
    }
    let db = &heard.engine.db;
    counting::recall_if_changed(db, guild_id, &channel_id, &message_id.to_string(), content).await
}

//! The channel of a server that follows the points of its clans.
//!
//! They come in bursts, a raid paying everyone at once: they wait a few
//! seconds and leave together, one line each when they are few, summed up by
//! clan otherwise. Those of a same drop come over its whole life and wait for
//! its end.
mod lines;
mod summary;

use std::sync::{Mutex, PoisonError};

use runique::prelude::*;
use runique::translation::Lang;

pub use self::lines::clan_name;
use base_database::data_server::data_server;
use base_discord::{
    requests::messages::{self, Message},
    server_content::channels,
};
use entities_community_life::clan;
use entities_servers::guild;

const WAIT: Duration = Duration::from_secs(5);
/// However late a group ends, it doesn't stay in memory longer.
const LONGEST_WAIT: Duration = Duration::from_secs(6 * 3600);
/// Beyond that many in a burst, they are only counted.
const MOST_KEPT: usize = 2000;
/// Beyond that many, they are summed up.
const MOST_DETAILED: usize = 10;

/// Points gained or lost, as the channel tells of them.
pub struct Movement {
    pub clan_id: String,
    pub user_id: String,
    pub amount: i64,
    pub source: &'static str,
    /// The part of a stake the member didn't have.
    pub credit: i64,
}

/// Movements that leave together though they come far apart.
pub struct Group {
    pub key: String,
    /// When they leave at the latest, if [`release`] isn't called before.
    pub ends_at: NaiveDateTime,
}

#[derive(Default)]
struct Waiting {
    movements: Vec<Movement>,
    /// Those over [`MOST_KEPT`].
    uncounted: usize,
    /// Tells this burst from the next one of the same name.
    turn: u64,
}

/// The bursts on hold: by server, or by server and group.
static WAITING: LazyLock<Mutex<HashMap<String, Waiting>>> = LazyLock::new(Mutex::default);

/// Holds `movement` until its burst or its `group` leaves.
pub fn queue(db: &ADb, guild_id: &str, movement: Movement, group: Option<&Group>) {
    let name = name_of(guild_id, group.map(|group| group.key.as_str()));
    let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    let next_turn = next_turn();
    let mut is_first = false;
    let burst = waiting.entry(name.clone()).or_insert_with(|| {
        is_first = true;
        Waiting {
            turn: next_turn,
            ..Waiting::default()
        }
    });
    if burst.movements.len() < MOST_KEPT {
        burst.movements.push(movement);
    } else {
        burst.uncounted += 1;
    }
    drop(waiting);
    if !is_first {
        return;
    }

    let wait = group.map_or(WAIT, |group| {
        let left = group.ends_at - Utc::now().naive_utc();
        left.to_std().unwrap_or(WAIT).clamp(WAIT, LONGEST_WAIT)
    });
    let (db, guild_id) = (db.clone(), guild_id.to_string());
    tokio::spawn(async move {
        tokio::time::sleep(wait).await;
        if let Some(burst) = taken(&name, Some(next_turn)) {
            publish(&db, &guild_id, burst).await;
        }
    });
}

/// Publishes a group now: its drop just closed. Nothing happens when it held
/// nothing or already left.
pub fn release(db: &ADb, guild_id: &str, group: &str) {
    let Some(burst) = taken(&name_of(guild_id, Some(group)), None) else {
        return;
    };
    let (db, guild_id) = (db.clone(), guild_id.to_string());
    tokio::spawn(async move { publish(&db, &guild_id, burst).await });
}

/// Publishes a text already written: a summary its author made. `false` when
/// the server follows no point in a channel.
pub async fn post(db: &ADb, guild_id: &str, text: &str) -> Result<bool, DbErr> {
    let Some(channel_id) = channel_of(db, guild_id).await? else {
        return Ok(false);
    };
    let lines = text.split('\n').map(str::to_string).collect();
    Ok(send_all(guild_id, &channel_id, lines::in_messages(lines)).await)
}

fn name_of(guild_id: &str, group: Option<&str>) -> String {
    group.map_or_else(
        || guild_id.to_string(),
        |group| format!("{guild_id}:{group}"),
    )
}

fn next_turn() -> u64 {
    use std::sync::atomic::{AtomicU64, Ordering};

    static TURN: AtomicU64 = AtomicU64::new(1);
    TURN.fetch_add(1, Ordering::Relaxed)
}

/// Takes the burst `name` out; only the one of `turn`, when it is said.
fn taken(name: &str, turn: Option<u64>) -> Option<Waiting> {
    let mut waiting = WAITING.lock().unwrap_or_else(PoisonError::into_inner);
    let burst = waiting.get(name)?;
    if turn.is_some_and(|turn| turn != burst.turn) {
        return None;
    }
    waiting.remove(name)
}

/// Where the server follows the points; `None` when it doesn't.
async fn channel_of(db: &ADb, guild_id: &str) -> Result<Option<String>, DbErr> {
    let chosen: Option<(bool, Option<String>)> = guild::Entity::find_by_id(guild_id)
        .select_only()
        .columns([
            guild::Column::ClansEnabled,
            guild::Column::ClanPointsFeedChannelId,
        ])
        .into_tuple()
        .one(db)
        .await?;
    Ok(chosen
        .filter(|(is_open, _)| *is_open)
        .and_then(|(_, channel_id)| channel_id)
        .filter(|channel_id| !channel_id.is_empty()))
}

async fn publish(db: &ADb, guild_id: &str, burst: Waiting) {
    if let Err(error) = try_to_publish(db, guild_id, burst).await {
        tracing::error!(%error, guild_id, "flux des points de clan non publié");
    }
}

async fn try_to_publish(db: &ADb, guild_id: &str, burst: Waiting) -> Result<(), DbErr> {
    let Some(channel_id) = channel_of(db, guild_id).await? else {
        return Ok(());
    };
    let names = names_of(db, guild_id, &burst.movements).await?;
    // The channel speaks French whatever the server's language, as in the bot.
    let lang = Lang::from("fr");
    let texts = if burst.movements.len() > MOST_DETAILED {
        vec![summary::written(
            &lang,
            &burst.movements,
            &names,
            burst.uncounted,
        )]
    } else {
        let lines = burst
            .movements
            .iter()
            .map(|movement| lines::line(&lang, movement, &names))
            .collect();
        lines::in_messages(lines)
    };
    send_all(guild_id, &channel_id, texts).await;
    Ok(())
}

async fn names_of(
    db: &ADb,
    guild_id: &str,
    movements: &[Movement],
) -> Result<HashMap<String, String>, DbErr> {
    let data_id = data_server(db, guild_id).await;
    let clans: HashSet<&str> = movements
        .iter()
        .map(|movement| movement.clan_id.as_str())
        .collect();
    let clans: Vec<&str> = clans.into_iter().collect();
    let names: Vec<(String, String)> =
        search!(clan::Entity => GuildId eq data_id.as_str(), Id in (clans))
            .into_select()
            .select_only()
            .columns([clan::Column::Id, clan::Column::Name])
            .into_tuple()
            .all(db)
            .await?;
    Ok(names.into_iter().collect())
}

/// Posts the texts, which notify nobody; `false` when the channel can't be
/// written in.
async fn send_all(guild_id: &str, channel_id: &str, texts: Vec<String>) -> bool {
    match channels::to_write_in(guild_id, channel_id).await {
        Ok(Some(_)) => {}
        Ok(None) => {
            tracing::warn!(guild_id, channel_id, "salon du flux des points introuvable");
            return false;
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, channel_id, "salon du flux des points illisible");
            return false;
        }
    }
    for text in texts {
        if let Err(error) = messages::post(channel_id, &Message::text(text)).await {
            tracing::warn!(%error, guild_id, channel_id, "flux des points de clan non envoyé");
            return false;
        }
    }
    true
}

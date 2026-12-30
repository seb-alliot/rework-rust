//! Which accounts are bots: Discord rarely says it of someone who is only named. Those seen
//! acting are remembered, and the TypeScript bot writes in Redis those of each server.
use std::{
    sync::{Mutex, PoisonError, RwLock},
    time::Instant,
};

use runique::prelude::{AEngine, Duration, HashMap, HashSet, LazyLock};
use twilight_model::gateway::{event::Event, payload::incoming::GuildCreate};

use base_redis::member_directory;
use discord_shared::module::Heard;

/// Between two readings of the bots of a server.
const PERIOD: Duration = Duration::from_secs(3600);
/// The same when Redis had none: the TypeScript bot may be starting.
const SHORT_PERIOD: Duration = Duration::from_secs(60);

static BOTS: LazyLock<RwLock<HashSet<u64>>> = LazyLock::new(RwLock::default);
/// When the bots of each server are to be read again.
static NEXT_READING: LazyLock<Mutex<HashMap<String, Instant>>> = LazyLock::new(Mutex::default);

pub fn remember(account: u64) {
    if !is_known(account) {
        let mut bots = BOTS.write().unwrap_or_else(PoisonError::into_inner);
        bots.insert(account);
    }
}

fn is_known(account: u64) -> bool {
    let bots = BOTS.read().unwrap_or_else(PoisonError::into_inner);
    bots.contains(&account)
}

/// Whether the account is a bot. One never heard of is supposed to be a member.
pub async fn is_one(engine: &AEngine, guild_id: &str, account: u64) -> bool {
    if is_known(account) {
        return true;
    }
    if !is_to_be_read(guild_id) {
        return false;
    }
    let there = member_directory::live(engine, guild_id).await.bots;
    if there.is_empty() {
        read_again_in(guild_id, SHORT_PERIOD);
        return false;
    }
    let ids = there.iter().filter_map(|id| id.parse::<u64>().ok());
    let mut bots = BOTS.write().unwrap_or_else(PoisonError::into_inner);
    bots.extend(ids);
    bots.contains(&account)
}

/// `true` for one caller, who reads them; the others go on with what is known.
fn is_to_be_read(guild_id: &str) -> bool {
    {
        let next = NEXT_READING.lock().unwrap_or_else(PoisonError::into_inner);
        if next.get(guild_id).is_some_and(|at| *at > Instant::now()) {
            return false;
        }
    }
    read_again_in(guild_id, PERIOD);
    true
}

fn read_again_in(guild_id: &str, period: Duration) {
    let mut next = NEXT_READING.lock().unwrap_or_else(PoisonError::into_inner);
    next.insert(guild_id.to_string(), Instant::now() + period);
}

/// Discord describes those in voice with the server.
pub fn on_server_found(heard: &Heard) {
    if let Event::GuildCreate(found) = &heard.event
        && let GuildCreate::Available(server) = &**found
    {
        let bots = server.members.iter().filter(|member| member.user.bot);
        bots.for_each(|member| remember(member.user.id.get()));
    }
}

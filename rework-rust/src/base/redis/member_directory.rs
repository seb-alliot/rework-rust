//! What the bot copies in Redis of the members it holds in its memory: who
//! they are (`discord-members:<server>`), whether they are online
//! (`discord-presences:<server>`), the voice channel they are in
//! (`discord-voice:<server>`) and which of them are bots
//! (`discord-bots:<server>`).
//!
//! Someone missing from the first may still be on the server: the bot only
//! writes those it has met. The other three always hold `MARKER`: with it
//! alone there is nobody, without the key nothing is known, the bot being
//! stopped. All are out of `guild:<id>:`: a write of the dashboard doesn't
//! empty them.
use redis::{AsyncCommands, RedisResult};
use runique::prelude::{serde_json, *};

use crate::connection::shared_redis;
use base_discord_people::presence_status::PresenceStatus;

/// Written by the bot so that a key exists even with nobody in it.
const MARKER: &str = "-";

/// The tag of a server beside a member's name, as the pages show it.
#[derive(Clone, Deserialize, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ServerTag {
    pub guild_id: String,
    pub tag: String,
    pub badge_url: Option<String>,
}

/// A member as the bot last saw them. It also writes `isBot` and `joinedAt`, which
/// nothing here reads.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct DirectoryMember {
    pub username: String,
    global_name: Option<String>,
    display_name: String,
    /// In 256 pixels, `None` for someone who never chose a picture.
    pub avatar_url: Option<String>,
    pub server_tag: Option<ServerTag>,
    /// An ISO date.
    pub boosting_since: Option<String>,
    /// Those who left are kept, to be named still.
    pub on_server: bool,
    /// Without the one everybody has.
    #[serde(default)]
    pub roles: Vec<String>,
    /// Those they left with, once they are gone.
    #[serde(default)]
    roles_before: Vec<String>,
}

impl DirectoryMember {
    /// Their roles, or those they left with: a departure may be read before it is written
    /// here, or after.
    pub fn last_roles(self) -> Vec<String> {
        if self.on_server {
            self.roles
        } else {
            self.roles_before
        }
    }

    /// The name they show on the server, their account's once they left.
    pub fn shown_name(&self) -> &str {
        if self.on_server {
            return &self.display_name;
        }
        self.global_name.as_deref().unwrap_or(&self.username)
    }
}

/// Those of `user_ids` the bot has met, by identifier.
pub async fn members(
    engine: &AEngine,
    guild_id: &str,
    user_ids: &[&str],
) -> HashMap<String, DirectoryMember> {
    let written = fields(engine, format!("discord-members:{guild_id}"), user_ids).await;
    written
        .into_iter()
        .filter_map(
            |(user_id, member)| match serde_json::from_str::<DirectoryMember>(&member) {
                Ok(member) => Some((user_id, member)),
                Err(error) => {
                    tracing::warn!(%error, %user_id, "fiche de l'annuaire illisible");
                    None
                }
            },
        )
        .collect()
}

/// Whether each of `user_ids` is online; nobody is found while the bot is
/// stopped. The bot doesn't apply the refusals to be followed there: the
/// reader must.
pub async fn presences(
    engine: &AEngine,
    guild_id: &str,
    user_ids: &[&str],
) -> HashMap<String, PresenceStatus> {
    if user_ids.is_empty() {
        return HashMap::new();
    }
    let mut wanted = vec![MARKER];
    wanted.extend(user_ids);
    let written = fields(engine, format!("discord-presences:{guild_id}"), &wanted).await;
    let is_known = written.contains_key(MARKER);
    user_ids
        .iter()
        .filter_map(|user_id| {
            let status = match written.get(*user_id) {
                Some(word) => PresenceStatus::named(word)?,
                None if is_known => PresenceStatus::Offline,
                None => return None,
            };
            Some(((*user_id).to_string(), status))
        })
        .collect()
}

/// Who is there at this moment, bots included.
#[derive(Default)]
pub struct Live {
    /// Those online, idle or not to be disturbed, by identifier.
    pub presences: HashMap<String, PresenceStatus>,
    pub in_voice: HashSet<String>,
    pub bots: HashSet<String>,
}

/// Who is there on the server, read in one go; nobody while the bot is
/// stopped or without Redis.
pub async fn live(engine: &AEngine, guild_id: &str) -> Live {
    type Written = (
        HashMap<String, String>,
        HashMap<String, String>,
        HashSet<String>,
    );

    let Some(mut redis) = shared_redis(engine) else {
        return Live::default();
    };
    let written: RedisResult<Written> = redis::pipe()
        .hgetall(format!("discord-presences:{guild_id}"))
        .hgetall(format!("discord-voice:{guild_id}"))
        .smembers(format!("discord-bots:{guild_id}"))
        .query_async(&mut redis)
        .await;
    let (presences, voice, mut bots) = match written {
        Ok(written) => written,
        Err(error) => {
            tracing::warn!(%error, guild_id, "présences en direct illisibles");
            return Live::default();
        }
    };
    bots.remove(MARKER);
    Live {
        // The marker names no status.
        presences: presences
            .into_iter()
            .filter_map(|(user_id, word)| Some((user_id, PresenceStatus::named(&word)?)))
            .collect(),
        in_voice: voice
            .into_keys()
            .filter(|user_id| user_id != MARKER)
            .collect(),
        bots,
    }
}

/// Whether the bot holds every member of the server, and so every bot. `false` while it
/// is stopped.
pub async fn knows_everyone(engine: &AEngine, guild_id: &str) -> bool {
    const COMPLETE: &str = "complete";

    let written = fields(engine, format!("discord-directory:{guild_id}"), &[COMPLETE]).await;
    written.get(COMPLETE).is_some_and(|written| written == "1")
}

/// How many members are in each voice channel at this moment, by channel; nothing
/// while the bot is stopped.
pub async fn sizes_of_voice_channels(engine: &AEngine, guild_id: &str) -> HashMap<String, usize> {
    let Some(mut redis) = shared_redis(engine) else {
        return HashMap::new();
    };
    let key = format!("discord-voice:{guild_id}");
    let written: RedisResult<HashMap<String, String>> = redis.hgetall(key).await;
    let mut sizes = HashMap::new();
    match written {
        Ok(places) => {
            for (user_id, channel_id) in places {
                if user_id != MARKER {
                    *sizes.entry(channel_id).or_default() += 1;
                }
            }
        }
        Err(error) => tracing::warn!(%error, guild_id, "salons vocaux occupés illisibles"),
    }
    sizes
}

/// The `wanted` fields of a hash, in one call. Without Redis, none is found.
async fn fields(engine: &AEngine, key: String, wanted: &[&str]) -> HashMap<String, String> {
    if wanted.is_empty() {
        return HashMap::new();
    }
    let Some(mut redis) = shared_redis(engine) else {
        return HashMap::new();
    };
    let found: RedisResult<Vec<Option<String>>> = redis.hmget(key.as_str(), wanted).await;
    match found {
        Ok(found) => wanted
            .iter()
            .zip(found)
            .filter_map(|(field, value)| Some(((*field).to_string(), value?)))
            .collect(),
        Err(error) => {
            tracing::warn!(%error, key, "annuaire des membres illisible");
            HashMap::new()
        }
    }
}

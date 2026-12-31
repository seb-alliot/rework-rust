//! What Discord says of a server, its channels, its roles and its members.
mod described_member;
mod described_server;

use std::time::Duration;

use runique::{
    prelude::{Arc, Deserialize, HashMap, LazyLock, tokio, tracing},
    tokio::sync::OnceCell,
};

use crate::{
    DiscordError,
    requests::{
        api::as_bot,
        checked_id,
        recent::{Recent, STALE_TTL},
    },
};
use base_writing::format::is_discord_id;

pub use described_member::{Member, User};
pub use described_server::{Channel, Role, Server};

const SERVER_TTL: Duration = Duration::from_secs(10);

/// Someone losing their rights keeps them this long at most.
const MEMBER_TTL: Duration = Duration::from_secs(30);

/// As long as the bot keeps them for the statistics (`getGuildMembers`).
const ALL_MEMBERS_TTL: Duration = Duration::from_secs(300);
/// The members of a big server weigh several megabytes.
const MOST_SERVERS_WITH_MEMBERS: usize = 20;

/// The kinds of channel the dashboard tells apart.
pub mod kind {
    pub const TEXT: u8 = 0;
    pub const VOICE: u8 = 2;
    pub const CATEGORY: u8 = 4;
    pub const ANNOUNCEMENT: u8 = 5;
    pub const ANNOUNCEMENT_THREAD: u8 = 10;
    pub const PUBLIC_THREAD: u8 = 11;
    pub const PRIVATE_THREAD: u8 = 12;
    pub const STAGE: u8 = 13;
    pub const FORUM: u8 = 15;
    pub const MEDIA: u8 = 16;

    pub fn is_thread(kind: u8) -> bool {
        matches!(kind, ANNOUNCEMENT_THREAD | PUBLIC_THREAD | PRIVATE_THREAD)
    }

    /// Whether messages can be posted in such a channel.
    pub fn takes_messages(kind: u8) -> bool {
        matches!(
            kind,
            TEXT | VOICE
                | ANNOUNCEMENT
                | ANNOUNCEMENT_THREAD
                | PUBLIC_THREAD
                | PRIVATE_THREAD
                | STAGE
        )
    }
}

static SERVERS: LazyLock<Recent<Option<Server>>> =
    LazyLock::new(|| Recent::new(SERVER_TTL, STALE_TTL));

static MEMBERS: LazyLock<Recent<Option<Member>>> =
    LazyLock::new(|| Recent::new(MEMBER_TTL, MEMBER_TTL));

static ALL_MEMBERS: LazyLock<Recent<Vec<Member>>> = LazyLock::new(|| {
    Recent::new(ALL_MEMBERS_TTL, STALE_TTL).keeping_at_most(MOST_SERVERS_WITH_MEMBERS)
});

/// The server `id`; `None` when the bot isn't in it.
pub async fn server(id: &str) -> Result<Arc<Option<Server>>, DiscordError> {
    SERVERS.get(id, false, ask_server(id)).await
}

/// The server `id` asked again now, and kept for who reads it next: for a write that
/// can't rely on a kept answer, or to call once something of it was changed.
pub async fn read_again(id: &str) -> Result<Arc<Option<Server>>, DiscordError> {
    SERVERS.get(id, true, ask_server(id)).await
}

/// The server `id` as last read, when an answer is still kept: nothing is
/// asked.
pub fn kept_server(id: &str) -> Option<Arc<Option<Server>>> {
    SERVERS.kept(id)
}

/// The members of a server whose name starts with `text`, `most` at the most
/// (Discord gives 1000).
pub async fn search_members(
    guild_id: &str,
    text: &str,
    most: u64,
) -> Result<Vec<Member>, DiscordError> {
    let guild_id = checked_id(guild_id)?;
    let text = runique::urlencoding::encode(text);
    as_bot(&format!(
        "/guilds/{guild_id}/members/search?query={text}&limit={most}"
    ))
    .await
}

/// All the members of a server, asked a thousand at a time: each answer says
/// where the next one starts.
pub async fn ask_members(guild_id: &str) -> Result<Vec<Member>, DiscordError> {
    const MOST_AT_ONCE: usize = 1000;

    let guild_id = checked_id(guild_id)?;
    let mut members: Vec<Member> = Vec::new();
    loop {
        let after = members.last().map_or("0", Member::id);
        let page: Vec<Member> = as_bot(&format!(
            "/guilds/{guild_id}/members?limit={MOST_AT_ONCE}&after={after}"
        ))
        .await?;
        let is_last = page.len() < MOST_AT_ONCE;
        members.extend(page);
        if is_last {
            return Ok(members);
        }
    }
}

/// All the members of a server as of a few minutes ago at most, for what counts
/// them or tells them apart: see [`ask_members`] for what needs them now.
pub async fn all_members(guild_id: &str) -> Result<Arc<Vec<Member>>, DiscordError> {
    ALL_MEMBERS
        .get(guild_id, false, ask_members(guild_id))
        .await
}

/// Makes [`all_members`] ask again: a role was just given or taken back, and who has it
/// is read next.
pub fn forget_all_members(guild_id: &str) {
    ALL_MEMBERS.forget(guild_id);
}

/// The member `user_id` of the server `guild_id`; `None` for someone who isn't
/// in it.
pub async fn member(guild_id: &str, user_id: &str) -> Result<Arc<Option<Member>>, DiscordError> {
    MEMBERS
        .get(
            &format!("{guild_id}:{user_id}"),
            false,
            ask_member(guild_id, user_id),
        )
        .await
}

/// The member asked again now, and kept for who reads them next, like [`read_again`].
pub async fn read_member_again(
    guild_id: &str,
    user_id: &str,
) -> Result<Arc<Option<Member>>, DiscordError> {
    MEMBERS
        .get(
            &format!("{guild_id}:{user_id}"),
            true,
            ask_member(guild_id, user_id),
        )
        .await
}

/// The member as they are now, for what can't rely on a kept answer.
pub async fn ask_member(guild_id: &str, user_id: &str) -> Result<Option<Member>, DiscordError> {
    if !is_discord_id(guild_id) || !is_discord_id(user_id) {
        return Ok(None);
    }
    none_if_unavailable(as_bot(&format!("/guilds/{guild_id}/members/{user_id}")).await)
}

/// The account `id`, on any server or none; `None` when Discord has no such
/// account.
pub async fn ask_user(id: &str) -> Result<Option<User>, DiscordError> {
    if !is_discord_id(id) {
        return Ok(None);
    }
    none_if_unavailable(as_bot(&format!("/users/{id}")).await)
}

/// How many members have each role, by role: Discord leaves out the one
/// everybody has.
pub async fn ask_role_sizes(guild_id: &str) -> Result<HashMap<String, i64>, DiscordError> {
    let guild_id = checked_id(guild_id)?;
    as_bot(&format!("/guilds/{guild_id}/roles/member-counts")).await
}

/// The bot's own identifier, asked once: it never changes.
pub async fn bot_id() -> Result<String, DiscordError> {
    static BOT_ID: OnceCell<String> = OnceCell::const_new();

    BOT_ID
        .get_or_try_init(|| async { Ok(as_bot::<User>("/users/@me").await?.id) })
        .await
        .cloned()
}

/// The server as it is now, for what can't rely on a kept answer.
pub async fn ask_server(id: &str) -> Result<Option<Server>, DiscordError> {
    #[derive(Deserialize)]
    struct Threads {
        threads: Vec<Channel>,
    }

    if !is_discord_id(id) {
        return Ok(None);
    }
    let server = format!("/guilds/{id}?with_counts=true");
    let channels = format!("/guilds/{id}/channels");
    let threads = format!("/guilds/{id}/threads/active");
    let (server, channels, threads) = tokio::join!(
        as_bot::<Server>(&server),
        as_bot::<Vec<Channel>>(&channels),
        as_bot::<Threads>(&threads),
    );
    let Some(mut server) = none_if_unavailable(server)? else {
        return Ok(None);
    };
    server.channels = channels?;
    match threads {
        Ok(threads) => server.channels.extend(threads.threads),
        Err(error) => tracing::warn!(%error, guild_id = id, "fils du serveur illisibles"),
    }
    Ok(Some(server))
}

/// Discord refuses what the bot can't see and what doesn't exist.
fn none_if_unavailable<T>(answer: Result<T, DiscordError>) -> Result<Option<T>, DiscordError> {
    match answer {
        Ok(value) => Ok(Some(value)),
        Err(DiscordError::Refused(403 | 404)) => Ok(None),
        Err(error) => Err(error),
    }
}

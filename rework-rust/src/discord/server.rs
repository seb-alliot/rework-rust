//! What Discord says of a server, its channels, its roles and its members.
use std::time::Duration;

use runique::prelude::{Arc, Deserialize, LazyLock, tokio, tracing};

use super::{
    DiscordError,
    api::as_bot,
    permissions::{self, ADMINISTRATOR, VIEW_CHANNEL},
    recent::{Recent, STALE_TTL},
};

const SERVER_TTL: Duration = Duration::from_secs(10);

/// Someone losing their rights keeps them this long at most.
const MEMBER_TTL: Duration = Duration::from_secs(30);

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
}

#[derive(Deserialize)]
pub struct Role {
    pub id: String,
    pub name: String,
    #[serde(default)]
    permissions: String,
    #[serde(default)]
    pub position: i64,
    /// Held by a bot, an integration or the server's boosters.
    #[serde(default)]
    pub managed: bool,
    #[serde(default)]
    pub color: u32,
}

impl Role {
    pub fn permission_names(&self) -> Vec<&'static str> {
        permissions::names(permissions::parse(&self.permissions))
    }
}

#[derive(Deserialize)]
struct Overwrite {
    /// A role or a member: Discord's identifiers are never shared.
    id: String,
    #[serde(default)]
    allow: String,
    #[serde(default)]
    deny: String,
}

#[derive(Deserialize)]
pub struct Channel {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: u8,
    #[serde(default)]
    pub name: String,
    /// A thread has none.
    #[serde(default)]
    pub position: i64,
    parent_id: Option<String>,
    #[serde(default)]
    permission_overwrites: Vec<Overwrite>,
}

impl Channel {
    pub fn is_thread(&self) -> bool {
        matches!(
            self.kind,
            kind::ANNOUNCEMENT_THREAD | kind::PUBLIC_THREAD | kind::PRIVATE_THREAD
        )
    }

    /// What the channel allows and denies to a role or a member.
    pub fn rule_of(&self, id: &str) -> (u128, u128) {
        self.permission_overwrites
            .iter()
            .find(|rule| rule.id == id)
            .map_or((0, 0), |rule| {
                (
                    permissions::parse(&rule.allow),
                    permissions::parse(&rule.deny),
                )
            })
    }
}

#[derive(Deserialize)]
pub struct Server {
    id: String,
    pub name: String,
    /// The language the server declares.
    pub preferred_locale: Option<String>,
    owner_id: String,
    pub roles: Vec<Role>,
    /// With the threads still open.
    #[serde(skip)]
    pub channels: Vec<Channel>,
}

#[derive(Deserialize)]
pub struct Member {
    pub nick: Option<String>,
    roles: Vec<String>,
    user: User,
}

#[derive(Deserialize)]
struct User {
    id: String,
}

impl Member {
    pub fn id(&self) -> &str {
        &self.user.id
    }

    pub fn has_role(&self, role_id: &str) -> bool {
        self.roles.iter().any(|role| role == role_id)
    }
}

impl Server {
    /// Whether the role is the one every member has.
    pub fn is_everyone(&self, role: &Role) -> bool {
        role.id == self.id
    }

    /// The member's roles, with the one everybody has.
    pub fn roles_of(&self, member: &Member) -> impl Iterator<Item = &Role> {
        self.roles
            .iter()
            .filter(|role| self.is_everyone(role) || member.has_role(&role.id))
    }

    /// Whether Discord lets the member manage the server.
    pub fn is_admin(&self, member: &Member) -> bool {
        permissions::manage_server(self.permissions_of(member))
    }

    /// Whether the member sees the channel `channel_id`.
    pub fn shows(&self, channel_id: &str, member: &Member) -> bool {
        self.allows(channel_id, member, VIEW_CHANNEL)
    }

    /// Whether the member has all the permissions `needed` in the channel
    /// `channel_id`.
    pub fn allows(&self, channel_id: &str, member: &Member, needed: u128) -> bool {
        let find = |id: &str| self.channels.iter().find(|channel| channel.id == id);
        let Some(mut channel) = find(channel_id) else {
            return false;
        };
        // A thread follows the channel it was opened in.
        if channel.is_thread() {
            let Some(parent) = channel.parent_id.as_deref().and_then(find) else {
                return false;
            };
            channel = parent;
        }

        let mut granted = self.permissions_of(member);
        if granted & ADMINISTRATOR != 0 {
            return true;
        }
        // Everybody's rules first, then those of the roles together, then the
        // member's own: each one corrects the former.
        let mut apply = |concerns: &dyn Fn(&str) -> bool| {
            let (mut allow, mut deny) = (0, 0);
            for rule in &channel.permission_overwrites {
                if concerns(&rule.id) {
                    allow |= permissions::parse(&rule.allow);
                    deny |= permissions::parse(&rule.deny);
                }
            }
            granted = (granted & !deny) | allow;
        };
        apply(&|id| id == self.id);
        apply(&|id| member.has_role(id));
        apply(&|id| id == member.id());
        granted & needed == needed
    }

    /// Whether everybody sees the channel.
    pub fn is_open(&self, channel: &Channel) -> bool {
        let granted = self
            .roles
            .iter()
            .find(|role| self.is_everyone(role))
            .map_or(0, |role| permissions::parse(&role.permissions));
        let (allow, deny) = channel.rule_of(&self.id);
        granted & ADMINISTRATOR != 0 || ((granted & !deny) | allow) & VIEW_CHANNEL != 0
    }

    /// Whether the member's roles give them `needed`. An administrator has
    /// every permission.
    pub fn grants(&self, member: &Member, needed: u128) -> bool {
        self.permissions_of(member) & (permissions::ADMINISTRATOR | needed) != 0
    }

    fn permissions_of(&self, member: &Member) -> u128 {
        if member.id() == self.owner_id {
            return u128::MAX;
        }
        self.roles_of(member)
            .fold(0, |all, role| all | permissions::parse(&role.permissions))
    }
}

static SERVERS: LazyLock<Recent<Option<Server>>> =
    LazyLock::new(|| Recent::new(SERVER_TTL, STALE_TTL));

static MEMBERS: LazyLock<Recent<Option<Member>>> =
    LazyLock::new(|| Recent::new(MEMBER_TTL, MEMBER_TTL));

/// The server `id`; `None` when the bot isn't in it.
pub async fn server(id: &str) -> Result<Arc<Option<Server>>, DiscordError> {
    SERVERS.get(id, false, ask_server(id)).await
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

/// The member as they are now, for what can't rely on a kept answer.
pub async fn ask_member(guild_id: &str, user_id: &str) -> Result<Option<Member>, DiscordError> {
    found(as_bot(&format!("/guilds/{guild_id}/members/{user_id}")).await)
}

/// The bot's own identifier.
pub async fn bot_id() -> Result<String, DiscordError> {
    Ok(as_bot::<User>("/users/@me").await?.id)
}

/// The server as it is now, for what can't rely on a kept answer.
pub async fn ask_server(id: &str) -> Result<Option<Server>, DiscordError> {
    #[derive(Deserialize)]
    struct Threads {
        threads: Vec<Channel>,
    }

    let server = format!("/guilds/{id}");
    let channels = format!("/guilds/{id}/channels");
    let threads = format!("/guilds/{id}/threads/active");
    let (server, channels, threads) = tokio::join!(
        as_bot::<Server>(&server),
        as_bot::<Vec<Channel>>(&channels),
        as_bot::<Threads>(&threads),
    );
    let Some(mut server) = found(server)? else {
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
fn found<T>(answer: Result<T, DiscordError>) -> Result<Option<T>, DiscordError> {
    match answer {
        Ok(value) => Ok(Some(value)),
        Err(DiscordError::Refused(403 | 404)) => Ok(None),
        Err(error) => Err(error),
    }
}

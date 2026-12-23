//! What Discord says of a server, its channels, its roles and its members.
use std::time::Duration;

use runique::{
    prelude::{Arc, Deserialize, HashMap, LazyLock, tokio, tracing},
    tokio::sync::OnceCell,
};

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
    /// Whether everybody may mention it.
    #[serde(default)]
    pub mentionable: bool,
}

impl Role {
    /// Whether the role alone gives `needed`.
    pub fn grants(&self, needed: u128) -> bool {
        permissions::include(permissions::parse(&self.permissions), needed)
    }

    /// Whether the role gives nothing at all.
    pub fn is_harmless(&self) -> bool {
        permissions::parse(&self.permissions) == 0
    }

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
pub struct ForumTag {
    pub id: String,
    pub name: String,
    /// Written for a usual emoji only, not for one of a server.
    pub emoji_name: Option<String>,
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
    /// The tags of a forum, none elsewhere.
    #[serde(default)]
    pub available_tags: Vec<ForumTag>,
}

impl Channel {
    /// The category of a channel, the channel of a thread.
    pub fn parent_id(&self) -> Option<&str> {
        self.parent_id.as_deref()
    }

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

/// The settings of a server in Discord's own security pages, under Discord's
/// numbers.
#[derive(Deserialize)]
pub struct Protection {
    #[serde(default)]
    pub verification_level: usize,
    /// Whether its moderators need a second factor: 0 or 1.
    #[serde(default)]
    pub mfa_level: u8,
    #[serde(default)]
    pub explicit_content_filter: usize,
    #[serde(default)]
    pub default_message_notifications: u8,
    #[serde(default)]
    pub widget_enabled: Option<bool>,
    #[serde(default)]
    pub features: Vec<String>,
    #[serde(default)]
    pub rules_channel_id: Option<String>,
}

#[derive(Deserialize)]
pub struct Server {
    id: String,
    pub name: String,
    /// The hash of its icon, when it has one.
    #[serde(default)]
    pub icon: Option<String>,
    /// The hash of its banner, when it has one.
    #[serde(default)]
    pub banner: Option<String>,
    /// The invitation of its own, when it has one.
    #[serde(default)]
    pub vanity_url_code: Option<String>,
    /// The language the server declares.
    pub preferred_locale: Option<String>,
    owner_id: String,
    /// Its members, bots included, as Discord estimates them.
    #[serde(default, rename = "approximate_member_count")]
    pub member_count: Option<i64>,
    /// Those of them who are there, whatever their status, as Discord
    /// estimates them.
    #[serde(default, rename = "approximate_presence_count")]
    pub presence_count: Option<i64>,
    /// What its boosts gave it, from 0 to 3.
    #[serde(default)]
    pub premium_tier: u8,
    #[serde(default, rename = "premium_subscription_count")]
    pub boost_count: Option<i64>,
    /// How Discord itself protects the server.
    #[serde(flatten)]
    pub protection: Protection,
    pub roles: Vec<Role>,
    /// With the threads still open.
    #[serde(skip)]
    pub channels: Vec<Channel>,
}

#[derive(Deserialize)]
pub struct Member {
    pub nick: Option<String>,
    /// The hash of the picture chosen for this server, when there is one.
    #[serde(default)]
    pub avatar: Option<String>,
    roles: Vec<String>,
    /// Since when the member boosts the server, when they do.
    #[serde(default)]
    pub premium_since: Option<String>,
    /// Since when the member is on the server.
    #[serde(default)]
    pub joined_at: Option<String>,
    pub user: User,
}

/// A Discord account.
#[derive(Deserialize)]
pub struct User {
    pub id: String,
    #[serde(default)]
    pub username: String,
    /// The four digits after the name, "0" for an account that has none left.
    #[serde(default)]
    discriminator: String,
    #[serde(default)]
    pub global_name: Option<String>,
    /// The hash of its picture.
    #[serde(default)]
    pub avatar: Option<String>,
    #[serde(default)]
    pub bot: bool,
    #[serde(default)]
    primary_guild: Option<PrimaryGuild>,
}

/// The server whose tag an account shows next to its name.
#[derive(Deserialize)]
struct PrimaryGuild {
    identity_guild_id: Option<String>,
    identity_enabled: Option<bool>,
    tag: Option<String>,
    badge: Option<String>,
}

impl User {
    /// The name that tells the account from all the others.
    pub fn tag(&self) -> String {
        match self.discriminator.as_str() {
            "" | "0" => self.username.clone(),
            digits => format!("{}#{digits}", self.username),
        }
    }

    /// The tag shown next to the name, with its server and its badge; `None`
    /// for an account that shows none.
    pub fn server_tag(&self) -> Option<(&str, &str, Option<&str>)> {
        let shown = self.primary_guild.as_ref()?;
        let guild_id = shown.identity_guild_id.as_deref()?;
        let tag = shown.tag.as_deref().filter(|tag| !tag.is_empty())?;
        (shown.identity_enabled == Some(true)).then_some((guild_id, tag, shown.badge.as_deref()))
    }
}

impl Member {
    pub fn id(&self) -> &str {
        &self.user.id
    }

    /// The name the member shows on the server: the one chosen there, else
    /// the account's.
    pub fn shown_name(&self) -> &str {
        let chosen = [self.nick.as_deref(), self.user.global_name.as_deref()];
        chosen
            .into_iter()
            .flatten()
            .find(|name| !name.is_empty())
            .unwrap_or(&self.user.username)
    }

    /// Without the one everybody has.
    pub fn role_ids(&self) -> impl Iterator<Item = &str> {
        self.roles.iter().map(String::as_str)
    }

    pub fn has_role(&self, role_id: &str) -> bool {
        self.roles.iter().any(|role| role == role_id)
    }
}

impl Server {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn channel(&self, id: &str) -> Option<&Channel> {
        self.channels.iter().find(|channel| channel.id == id)
    }

    /// The channel `id`, or the one it was opened in when it is a thread.
    pub fn channel_around<'a>(&'a self, id: &'a str) -> &'a str {
        self.channel(id)
            .filter(|channel| channel.is_thread())
            .and_then(Channel::parent_id)
            .unwrap_or(id)
    }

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

    pub fn is_owner(&self, member: &Member) -> bool {
        self.belongs_to(member.id())
    }

    pub fn owner_id(&self) -> &str {
        &self.owner_id
    }

    pub fn belongs_to(&self, user_id: &str) -> bool {
        user_id == self.owner_id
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
        self.everyone_may(channel, VIEW_CHANNEL)
    }

    /// Whether everybody has the permission `needed` in the channel.
    pub fn everyone_may(&self, channel: &Channel, needed: u128) -> bool {
        let granted = self
            .roles
            .iter()
            .find(|role| self.is_everyone(role))
            .map_or(0, |role| permissions::parse(&role.permissions));
        let (allow, deny) = channel.rule_of(&self.id);
        granted & ADMINISTRATOR != 0 || ((granted & !deny) | allow) & needed != 0
    }

    /// Whether the member's roles give them `needed`. An administrator has
    /// every permission.
    pub fn grants(&self, member: &Member, needed: u128) -> bool {
        permissions::include(self.permissions_of(member), needed)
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
    let text = urlencoding::encode(text);
    as_bot(&format!(
        "/guilds/{guild_id}/members/search?query={text}&limit={most}"
    ))
    .await
}

/// All the members of a server, asked a thousand at a time: each answer says
/// where the next one starts.
pub async fn ask_members(guild_id: &str) -> Result<Vec<Member>, DiscordError> {
    const MOST_AT_ONCE: usize = 1000;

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

/// The account `id`, on any server or none; `None` when Discord has no such
/// account.
pub async fn ask_user(id: &str) -> Result<Option<User>, DiscordError> {
    found(as_bot(&format!("/users/{id}")).await)
}

/// How many members have each role, by role: Discord leaves out the one
/// everybody has.
pub async fn ask_role_sizes(guild_id: &str) -> Result<HashMap<String, i64>, DiscordError> {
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

    let server = format!("/guilds/{id}?with_counts=true");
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

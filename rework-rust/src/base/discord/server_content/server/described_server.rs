//! A server, its channels and its roles, as Discord describes them.
use runique::prelude::Deserialize;

use super::{super::channels::Rule, described_member::Member, kind};
use crate::rights::permissions::{self, ADMINISTRATOR, VIEW_CHANNEL};

#[derive(Deserialize)]
pub struct Role {
    pub id: String,
    pub name: String,
    #[serde(default, deserialize_with = "permissions::written")]
    permissions: u128,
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
    /// Whether its members are listed apart.
    #[serde(default)]
    pub hoist: bool,
    /// The hash of its icon, when it has one.
    #[serde(default)]
    pub icon: Option<String>,
    #[serde(default)]
    pub unicode_emoji: Option<String>,
}

impl Role {
    /// Whether the role alone gives `needed`.
    pub fn grants(&self, needed: u128) -> bool {
        permissions::include(self.permissions, needed)
    }

    /// Whether the role gives nothing at all.
    pub fn is_harmless(&self) -> bool {
        self.permissions == 0
    }

    pub fn permissions(&self) -> u128 {
        self.permissions
    }

    pub fn permission_names(&self) -> Vec<&'static str> {
        permissions::names(self.permissions)
    }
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
    permission_overwrites: Vec<Rule>,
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
            .map_or((0, 0), |rule| (rule.allow, rule.deny))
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
    pub(super) id: String,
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
        let Some(mut channel) = self.channel(channel_id) else {
            return false;
        };
        // A thread follows the channel it was opened in.
        if channel.is_thread() {
            let Some(parent) = channel.parent_id().and_then(|id| self.channel(id)) else {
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
                    allow |= rule.allow;
                    deny |= rule.deny;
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
            .map_or(0, |role| role.permissions);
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
            .fold(0, |all, role| all | role.permissions)
    }
}

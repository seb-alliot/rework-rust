//! A server, its channels and its roles, as Discord describes them.
use std::collections::BTreeSet;

use runique::{
    prelude::{Deserialize, Deserializer},
    serde::de::IgnoredAny,
};

use super::{
    super::channels::{Rule, RulesOfChannel},
    described_member::Member,
    kind,
};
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
    /// Whose it is, for a managed one.
    #[serde(default)]
    tags: Option<RoleTags>,
}

#[derive(Deserialize)]
struct RoleTags {
    bot_id: Option<String>,
    /// Discord writes the tag, without a value, on the role of the boosters only.
    #[serde(default, deserialize_with = "is_written")]
    premium_subscriber: bool,
}

/// Whether the field is there, whatever it holds.
fn is_written<'de, D: Deserializer<'de>>(field: D) -> Result<bool, D::Error> {
    IgnoredAny::deserialize(field).map(|_| true)
}

impl Role {
    /// The bot the role was made for, when it is one's own.
    pub fn bot_id(&self) -> Option<&str> {
        self.tags.as_ref()?.bot_id.as_deref()
    }

    /// Whether Discord gives it to those who boost the server.
    pub fn is_of_boosters(&self) -> bool {
        self.tags
            .as_ref()
            .is_some_and(|tags| tags.premium_subscriber)
    }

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
    /// That of a server's emoji.
    pub emoji_id: Option<String>,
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
    #[serde(default)]
    pub topic: Option<String>,
    /// A thread has none.
    #[serde(default)]
    pub position: i64,
    parent_id: Option<String>,
    #[serde(default)]
    permission_overwrites: Vec<Rule>,
    /// The tags of a forum, none elsewhere.
    #[serde(default)]
    pub available_tags: Vec<ForumTag>,
    #[serde(default)]
    flags: u64,
    /// The last message posted there, which may be removed since; `None` where nobody
    /// ever wrote.
    #[serde(default)]
    pub last_message_id: Option<String>,
    /// Said of a thread only, as the next two.
    #[serde(default)]
    pub thread_metadata: Option<ThreadState>,
    #[serde(default)]
    pub message_count: Option<i64>,
    #[serde(default)]
    pub member_count: Option<i64>,
}

#[derive(Deserialize)]
pub struct ThreadState {
    #[serde(default)]
    pub archived: bool,
    #[serde(default)]
    pub locked: bool,
}

impl Channel {
    /// The category of a channel, the channel of a thread.
    pub fn parent_id(&self) -> Option<&str> {
        self.parent_id.as_deref()
    }

    /// Whether a forum refuses a post without a tag.
    pub fn requires_tag(&self) -> bool {
        const REQUIRE_TAG: u64 = 1 << 4;
        self.flags & REQUIRE_TAG != 0
    }

    /// Whether messages can be posted there.
    pub fn takes_messages(&self) -> bool {
        kind::takes_messages(self.kind)
    }

    pub fn is_thread(&self) -> bool {
        kind::is_thread(self.kind)
    }

    /// The roles and the members the rules of the channel give `needed`: Discord doesn't
    /// tell them apart by their identifier.
    pub fn given_to(&self, needed: u128) -> impl Iterator<Item = &str> {
        let rules = self.permission_overwrites.iter();
        rules
            .filter(move |rule| permissions::include(rule.allow, needed))
            .map(|rule| rule.id.as_str())
    }

    /// The roles and the members its rules name for `needed`, and whether they let them in:
    /// two channels with the same ones, closed to everybody, have the same readers.
    pub fn named_for(&self, needed: u128) -> BTreeSet<(&str, bool)> {
        let rules = self.permission_overwrites.iter();
        rules
            .filter(|rule| (rule.allow | rule.deny) & needed != 0)
            .map(|rule| (rule.id.as_str(), rule.allow & needed != 0))
            .collect()
    }

    /// The roles and the members it has rules for, with what each allows and denies.
    pub fn rules(&self) -> impl Iterator<Item = (&str, u128, u128)> {
        let rules = self.permission_overwrites.iter();
        rules.map(|rule| (rule.id.as_str(), rule.allow, rule.deny))
    }

    /// What the channel allows and denies to a role or a member.
    pub fn rule_of(&self, id: &str) -> (u128, u128) {
        self.permission_overwrites.rule_of(id)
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
    /// Where Discord itself writes: arrivals and boosts.
    #[serde(default)]
    pub system_channel_id: Option<String>,
}

/// Until when a server is closed, in ISO 8601.
#[derive(Deserialize)]
pub struct Closed {
    #[serde(default)]
    pub invites_disabled_until: Option<String>,
    #[serde(default)]
    pub dms_disabled_until: Option<String>,
}

#[derive(Deserialize)]
pub struct Server {
    pub(super) id: String,
    pub name: String,
    /// What it says of itself, when it says something.
    #[serde(default)]
    pub description: Option<String>,
    /// The hash of its icon, when it has one.
    #[serde(default)]
    pub icon: Option<String>,
    /// The hash of its banner, when it has one.
    #[serde(default)]
    pub banner: Option<String>,
    /// The hash of the picture behind its invitations, when it has one.
    #[serde(default)]
    pub splash: Option<String>,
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
    /// What `server_settings::close_for_incident` closed, when anything ever was.
    #[serde(default, rename = "incidents_data")]
    pub closed: Option<Closed>,
    pub roles: Vec<Role>,
    /// With the threads still open.
    #[serde(skip)]
    pub channels: Vec<Channel>,
}

impl Server {
    pub fn id(&self) -> &str {
        &self.id
    }

    pub fn role(&self, id: &str) -> Option<&Role> {
        self.roles.iter().find(|role| role.id == id)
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

    /// Whether the channel has the very rules of its category: changing one of its own
    /// would part them.
    pub fn follows_category(&self, channel: &Channel) -> bool {
        let Some(category) = channel.parent_id().and_then(|id| self.channel(id)) else {
            return false;
        };
        let said = |channel: &Channel| -> BTreeSet<(String, u128, u128)> {
            let rules = channel.permission_overwrites.iter();
            rules
                .map(|rule| (rule.id.clone(), rule.allow, rule.deny))
                .collect()
        };
        said(channel) == said(category)
    }

    /// All that a role gives in the channel to who has no other, the rules of the channel
    /// included. An administrator has every permission.
    pub fn given_by_role(&self, channel: &Channel, role: &Role) -> u128 {
        let of_everybody = self.role(&self.id).map_or(0, |role| role.permissions);
        let granted = of_everybody | role.permissions;
        if granted & ADMINISTRATOR != 0 {
            return u128::MAX;
        }
        let corrected = |granted: u128, (allow, deny): (u128, u128)| (granted & !deny) | allow;
        let granted = corrected(granted, channel.rule_of(&self.id));
        if self.is_everyone(role) {
            granted
        } else {
            corrected(granted, channel.rule_of(&role.id))
        }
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

    /// The names of the permissions the member's roles give them.
    pub fn permission_names_of(&self, member: &Member) -> Vec<&'static str> {
        permissions::names(self.permissions_of(member))
    }

    fn permissions_of(&self, member: &Member) -> u128 {
        if member.id() == self.owner_id {
            return u128::MAX;
        }
        self.roles_of(member)
            .fold(0, |all, role| all | role.permissions)
    }
}

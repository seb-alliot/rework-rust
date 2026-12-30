//! What is remembered of a channel, a role and a member: what the journals compare.
use runique::prelude::*;
use twilight_model::{
    channel::{Channel, ChannelType, permission_overwrite::PermissionOverwrite},
    gateway::payload::incoming::MemberUpdate,
    guild::{Member, Permissions, Role},
    id::{Id, marker::RoleMarker},
    util::{ImageHash, Timestamp},
};

#[derive(Clone, PartialEq)]
pub struct ChannelState {
    pub kind: ChannelType,
    pub name: String,
    pub topic: Option<String>,
    pub nsfw: Option<bool>,
    pub slow_mode: Option<u64>,
    pub parent: Option<u64>,
    pub bitrate: Option<u64>,
    pub user_limit: Option<u64>,
    pub overwrites: Vec<PermissionOverwrite>,
}

impl ChannelState {
    /// `None` for a channel without a name: a private conversation.
    pub fn of(channel: &Channel) -> Option<Self> {
        // Discord writes the fields of the channels on the categories too.
        let is_category = channel.kind == ChannelType::GuildCategory;
        let topic = channel.topic.clone().filter(|topic| !topic.is_empty());
        Some(Self {
            kind: channel.kind,
            name: channel.name.clone()?,
            topic,
            nsfw: (!is_category).then(|| channel.nsfw.unwrap_or(false)),
            slow_mode: channel
                .rate_limit_per_user
                .map(u64::from)
                .filter(|_| !is_category),
            parent: channel.parent_id.map(|id| id.get()),
            bitrate: channel.bitrate.map(u64::from),
            user_limit: channel.user_limit.map(u64::from),
            overwrites: channel.permission_overwrites.clone().unwrap_or_default(),
        })
    }
}

#[derive(Clone, PartialEq)]
pub struct RoleState {
    pub name: String,
    pub color: u64,
    pub is_hoisted: bool,
    pub is_mentionable: bool,
    pub position: i64,
    pub permissions: Permissions,
}

impl From<&Role> for RoleState {
    fn from(role: &Role) -> Self {
        Self {
            name: role.name.clone(),
            color: u64::from(role.colors.primary_color),
            is_hoisted: role.hoist,
            is_mentionable: role.mentionable,
            position: role.position,
            permissions: role.permissions,
        }
    }
}

#[derive(Clone, PartialEq)]
pub struct MemberState {
    pub nick: Option<String>,
    pub avatar: Option<ImageHash>,
    pub silenced_until: Option<Timestamp>,
    pub is_pending: bool,
    /// Sorted, without the one everybody has.
    pub roles: Vec<u64>,
}

impl From<&MemberUpdate> for MemberState {
    fn from(member: &MemberUpdate) -> Self {
        Self {
            nick: member.nick.clone(),
            avatar: member.avatar,
            silenced_until: member.communication_disabled_until,
            is_pending: member.pending,
            roles: sorted(&member.roles),
        }
    }
}

impl From<&Member> for MemberState {
    fn from(member: &Member) -> Self {
        Self {
            nick: member.nick.clone(),
            avatar: member.avatar,
            silenced_until: member.communication_disabled_until,
            is_pending: member.pending,
            roles: sorted(&member.roles),
        }
    }
}

impl MemberState {
    /// Discord leaves the date there once it is gone by, then takes it off at the next
    /// change of the member: nobody ended the exclusion then.
    pub fn without_ended_silence(mut self) -> Self {
        let now = Utc::now().timestamp();
        self.silenced_until = self.silenced_until.filter(|until| until.as_secs() > now);
        self
    }
}

fn sorted(roles: &[Id<RoleMarker>]) -> Vec<u64> {
    let mut roles: Vec<u64> = roles.iter().map(|id| id.get()).collect();
    roles.sort_unstable();
    roles
}

/// Those of `these` that aren't among `others`.
pub fn missing_from(others: &[u64], these: &[u64]) -> Vec<u64> {
    let missing = these.iter().filter(|id| !others.contains(id));
    missing.copied().collect()
}

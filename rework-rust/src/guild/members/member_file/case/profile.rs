//! Who the member is: their names, their pictures, their roles, what they did.
use std::cmp::Reverse;

use runique::prelude::*;

use base_discord::server_content::server::{Member, Role, Server, User};
use base_discord_people::{
    identities::{account_avatar, account_banner, avatar_of, member_banner, tag_badge},
    presence_status::PresenceStatus,
};
use base_writing::{
    format::{IsoDate, created_at_of_id, name_sort_key},
    sent_values::date_in,
};
use entities_servers::member_profile as profile;
use entities_team::staff_member;

const PICTURE: u16 = 256;
const BANNER: u16 = 1024;

/// All that is known of the member, by whom it comes from.
pub(super) struct Known<'a> {
    pub user_id: &'a str,
    pub server: &'a Server,
    /// `None` for somebody no longer on the server.
    pub present: Option<&'a Member>,
    pub account: Option<&'a User>,
    pub kept: Option<&'a profile::Model>,
    pub staff: Option<&'a staff_member::Model>,
    /// `None` for those who refused to have it followed too.
    pub presence: Option<PresenceStatus>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Profile<'a> {
    id: String,
    user_id: &'a str,
    user_tag: Option<String>,
    username: Option<&'a str>,
    global_name: Option<&'a str>,
    display_name: Option<&'a str>,
    avatar_url: Option<String>,
    banner_url: Option<String>,
    accent_color: Option<i32>,
    locale: Option<&'a str>,
    is_bot: bool,
    account_created_at: Option<IsoDate>,
    guild_joined_at: Option<IsoDate>,
    guild_left_at: Option<IsoDate>,
    first_seen_at: Option<IsoDate>,
    last_seen_at: Option<IsoDate>,
    last_message_at: Option<IsoDate>,
    last_message_channel_id: Option<&'a str>,
    message_count: i32,
    voice_session_count: i32,
    voice_time_seconds: i32,
    voice_last_channel_id: Option<&'a str>,
    voice_last_joined_at: Option<IsoDate>,
    voice_last_left_at: Option<IsoDate>,
    roles_snapshot: &'a [String],
    presence_status: Option<PresenceStatus>,
    pronouns: Option<String>,
    is_tutor: bool,
    staff_grade: Option<&'a str>,
    #[serde(rename = "isSuspectedDC")]
    is_suspected: bool,
    moderator_note: Option<&'a str>,
    is_on_server: bool,
}

impl<'a> Known<'a> {
    /// When they last joined, as Discord says it.
    pub fn joined_at(&self) -> Option<NaiveDateTime> {
        self.present?.joined_at.as_deref().and_then(date_in)
    }

    pub fn boosting_since(&self) -> Option<NaiveDateTime> {
        self.present?.premium_since.as_deref().and_then(date_in)
    }

    /// The name of their account, else those the database kept.
    pub fn name(&self) -> Option<&'a str> {
        let account = self.account;
        let global_name = account.and_then(|account| account.global_name.as_deref());
        global_name
            .or(account.map(|account| account.username.as_str()))
            .or(self.of_kept(|kept| kept.display_name.as_deref()))
            .or(self.of_kept(|kept| kept.global_name.as_deref()))
            .or(self.of_kept(|kept| kept.user_tag.as_deref()))
            .or(self.of_kept(|kept| kept.username.as_deref()))
    }

    /// The picture the graph of those they talk with shows.
    pub fn account_picture(&self, size: u16) -> Option<String> {
        self.of_kept(|kept| kept.avatar_url.clone())
            .or_else(|| account_avatar(self.account?, size))
    }

    fn of_kept<T>(&self, read: impl FnOnce(&'a profile::Model) -> Option<T>) -> Option<T> {
        self.kept.and_then(read)
    }

    /// Their roles, the highest first; those they had for somebody who left.
    pub fn roles(&self) -> Vec<&'a Role> {
        let snapshot = self.of_kept(|kept| kept.roles_snapshot.as_deref());
        let snapshot = snapshot.unwrap_or_default();
        let server = self.server;
        let has = |role: &&Role| match self.present {
            Some(present) => present.has_role(&role.id),
            None => snapshot.contains(&role.id),
        };
        let roles = server.roles.iter().filter(|role| !server.is_everyone(role));
        let mut roles: Vec<&Role> = roles.filter(has).collect();
        roles.sort_by_cached_key(|role| (Reverse(role.position), name_sort_key(&role.name)));
        roles
    }

    pub fn profile(&self, roles: &[&Role]) -> Profile<'a> {
        let (account, kept, server) = (self.account, self.kept, self.server);
        let is_on_server = self.present.is_some();
        let has_left = !is_on_server || kept.is_some_and(|kept| kept.guild_left_at.is_some());
        let global_name = account.and_then(|account| account.global_name.as_deref());
        let username = account.map(|account| account.username.as_str());
        let picture = self
            .present
            .and_then(|present| avatar_of(server.id(), present, PICTURE));
        let banner = self
            .present
            .and_then(|present| member_banner(server.id(), present, BANNER));
        let created_at = self.of_kept(|kept| kept.account_created_at);
        let joined_at = self.of_kept(|kept| kept.guild_joined_at);
        Profile {
            id: self
                .of_kept(|kept| Some(kept.id.clone()))
                .unwrap_or_else(|| format!("{}:{}", server.id(), self.user_id)),
            user_id: self.user_id,
            user_tag: account
                .map(User::tag)
                .or_else(|| self.of_kept(|kept| kept.user_tag.clone())),
            username: username.or(self.of_kept(|kept| kept.username.as_deref())),
            global_name: global_name.or(self.of_kept(|kept| kept.global_name.as_deref())),
            display_name: self
                .present
                .map(Member::shown_name)
                .or(self.of_kept(|kept| kept.display_name.as_deref()))
                .or(global_name)
                .or(username),
            avatar_url: picture
                .or_else(|| self.of_kept(|kept| kept.avatar_url.clone()))
                .or_else(|| account_avatar(account?, PICTURE)),
            banner_url: banner
                .or_else(|| account_banner(account?, BANNER))
                .or_else(|| self.of_kept(|kept| kept.banner_url.clone())),
            accent_color: self
                .of_kept(|kept| kept.accent_color)
                .or_else(|| account?.accent_color),
            locale: self.of_kept(|kept| kept.locale.as_deref()),
            is_bot: match (kept, account) {
                (Some(kept), _) => kept.is_bot,
                (None, Some(account)) => account.bot,
                (None, None) => false,
            },
            account_created_at: created_at
                .or_else(|| created_at_of_id(self.user_id))
                .map(IsoDate),
            guild_joined_at: joined_at.or_else(|| self.joined_at()).map(IsoDate),
            guild_left_at: self.of_kept(|kept| kept.guild_left_at).map(IsoDate),
            first_seen_at: kept.map(|kept| IsoDate(kept.first_seen_at)),
            last_seen_at: kept.map(|kept| IsoDate(kept.last_seen_at)),
            last_message_at: self.of_kept(|kept| kept.last_message_at).map(IsoDate),
            last_message_channel_id: self.of_kept(|kept| kept.last_message_channel_id.as_deref()),
            message_count: kept.map_or(0, |kept| kept.message_count),
            voice_session_count: kept.map_or(0, |kept| kept.voice_session_count),
            voice_time_seconds: kept.map_or(0, |kept| kept.voice_time_seconds),
            voice_last_channel_id: self.of_kept(|kept| kept.voice_last_channel_id.as_deref()),
            voice_last_joined_at: self.of_kept(|kept| kept.voice_last_joined_at).map(IsoDate),
            voice_last_left_at: self.of_kept(|kept| kept.voice_last_left_at).map(IsoDate),
            roles_snapshot: self
                .of_kept(|kept| kept.roles_snapshot.as_deref())
                .unwrap_or_default(),
            presence_status: self
                .presence
                .or_else(|| has_left.then_some(PresenceStatus::Left)),
            pronouns: pronouns(roles),
            is_tutor: self.staff.is_some_and(|staff| staff.is_tutor),
            staff_grade: self.staff.map(|staff| staff.grade.as_str()),
            is_suspected: kept.is_some_and(|kept| kept.is_suspected_dc),
            moderator_note: self.of_kept(|kept| kept.moderator_note.as_deref()),
            is_on_server,
        }
    }
}

/// Discord doesn't tell bots the pronouns of a member: a role named after them does.
fn pronouns(roles: &[&Role]) -> Option<String> {
    static PRONOUNS: LazyLock<Regex> = LazyLock::new(|| {
        let written =
            r"(?i)^\s*(il|elle|iel|ielle|ils|elles|he|she|they|xe|ze)(\s*/\s*\p{L}+)*\s*$";
        Regex::new(written).expect("a valid pattern")
    });

    let names = roles.iter().map(|role| role.name.trim());
    let pronouns: Vec<&str> = names.filter(|name| PRONOUNS.is_match(name)).collect();
    (!pronouns.is_empty()).then(|| pronouns.join(", "))
}

#[derive(Serialize)]
pub(super) struct ShownRole<'a> {
    id: &'a str,
    name: &'a str,
    mention: String,
    permissions: Vec<&'static str>,
    color: String,
}

impl<'a> From<&'a Role> for ShownRole<'a> {
    fn from(role: &'a Role) -> Self {
        Self {
            id: &role.id,
            name: &role.name,
            mention: format!("<@&{}>", role.id),
            permissions: role.permission_names(),
            color: format!("#{:06x}", role.color),
        }
    }
}

/// The server whose tag the member wears.
pub(super) struct Worn<'a> {
    pub guild_id: &'a str,
    pub tag: &'a str,
    pub badge: Option<&'a str>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct ServerTag<'a> {
    guild_id: &'a str,
    tag: &'a str,
    badge: Option<&'a str>,
    badge_url: Option<String>,
    server_name: Option<String>,
    server_icon_url: Option<String>,
    is_own_guild: bool,
    updated_at: Option<IsoDate>,
}

impl<'a> Known<'a> {
    /// As the account shows it, else as the database kept it.
    pub fn worn_tag(&self) -> Option<Worn<'a>> {
        let live = self.account.and_then(User::server_tag);
        let kept = || {
            let kept = self.kept?;
            let guild_id = kept.primary_guild_id.as_deref()?;
            let tag = kept.primary_guild_tag.as_deref()?;
            Some((guild_id, tag, kept.primary_guild_badge.as_deref()))
        };
        let (guild_id, tag, badge) = live.or_else(kept)?;
        let is_written = !guild_id.is_empty() && !tag.is_empty();
        is_written.then_some(Worn {
            guild_id,
            tag,
            badge,
        })
    }

    pub fn server_tag(
        &self,
        worn: Worn<'a>,
        (server_name, server_icon_url): (Option<String>, Option<String>),
    ) -> ServerTag<'a> {
        let Worn {
            guild_id,
            tag,
            badge,
        } = worn;
        let badge_url = badge.filter(|badge| !badge.is_empty());
        ServerTag {
            guild_id,
            tag,
            badge,
            badge_url: badge_url.map(|badge| tag_badge(guild_id, badge)),
            server_name,
            server_icon_url,
            is_own_guild: guild_id == self.server.id(),
            updated_at: self
                .of_kept(|kept| kept.primary_guild_updated_at)
                .map(IsoDate),
        }
    }
}

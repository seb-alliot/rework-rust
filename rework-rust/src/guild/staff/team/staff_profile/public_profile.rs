//! What the server knows of a member of the staff, as of any member.
use runique::prelude::*;

use base_writing::format::IsoDate;
use entities_servers::member_profile::Model;
use guild_core::user::public_profile::roles::{NamedRole, ShownRole, main_role};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct PublicProfile<'a> {
    id: &'a str,
    guild_id: &'a str,
    user_id: &'a str,
    user_tag: Option<&'a str>,
    username: Option<&'a str>,
    global_name: Option<&'a str>,
    display_name: Option<&'a str>,
    avatar_url: Option<&'a str>,
    banner_url: Option<&'a str>,
    accent_color: Option<i32>,
    locale: Option<&'a str>,
    is_bot: bool,
    bio: Option<&'a str>,
    is_profile_private: bool,
    account_created_at: Option<IsoDate>,
    guild_joined_at: Option<IsoDate>,
    guild_left_at: Option<IsoDate>,
    first_seen_at: IsoDate,
    last_seen_at: IsoDate,
    last_message_at: Option<IsoDate>,
    last_message_channel_id: Option<&'a str>,
    message_count: i32,
    voice_session_count: i32,
    voice_time_seconds: i32,
    voice_last_channel_id: Option<&'a str>,
    voice_last_joined_at: Option<IsoDate>,
    voice_last_left_at: Option<IsoDate>,
    roles_snapshot: &'a [String],
    #[serde(rename = "isSuspectedDC")]
    is_suspected_dc: bool,
    moderator_note: Option<&'a str>,
    created_at: IsoDate,
    updated_at: IsoDate,
    roles: Vec<ShownRole<'a>>,
    primary_role: Option<ShownRole<'a>>,
}

impl<'a> PublicProfile<'a> {
    pub fn of(profile: &'a Model, roles: &'a [NamedRole]) -> Self {
        Self {
            id: &profile.id,
            guild_id: &profile.guild_id,
            user_id: &profile.user_id,
            user_tag: profile.user_tag.as_deref(),
            username: profile.username.as_deref(),
            global_name: profile.global_name.as_deref(),
            display_name: profile.display_name.as_deref(),
            avatar_url: profile.avatar_url.as_deref(),
            banner_url: profile.banner_url.as_deref(),
            accent_color: profile.accent_color,
            locale: profile.locale.as_deref(),
            is_bot: profile.is_bot,
            bio: profile.bio.as_deref(),
            is_profile_private: profile.is_profile_private,
            account_created_at: profile.account_created_at.map(IsoDate),
            guild_joined_at: profile.guild_joined_at.map(IsoDate),
            guild_left_at: profile.guild_left_at.map(IsoDate),
            first_seen_at: IsoDate(profile.first_seen_at),
            last_seen_at: IsoDate(profile.last_seen_at),
            last_message_at: profile.last_message_at.map(IsoDate),
            last_message_channel_id: profile.last_message_channel_id.as_deref(),
            message_count: profile.message_count,
            voice_session_count: profile.voice_session_count,
            voice_time_seconds: profile.voice_time_seconds,
            voice_last_channel_id: profile.voice_last_channel_id.as_deref(),
            voice_last_joined_at: profile.voice_last_joined_at.map(IsoDate),
            voice_last_left_at: profile.voice_last_left_at.map(IsoDate),
            roles_snapshot: profile.roles_snapshot.as_deref().unwrap_or_default(),
            is_suspected_dc: profile.is_suspected_dc,
            moderator_note: profile.moderator_note.as_deref(),
            created_at: IsoDate(profile.created_at),
            updated_at: IsoDate(profile.updated_at),
            roles: roles.iter().map(ShownRole::from).collect(),
            primary_role: main_role(roles).map(ShownRole::from),
        }
    }
}

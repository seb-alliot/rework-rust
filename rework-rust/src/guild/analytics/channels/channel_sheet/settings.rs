//! The channel as Discord sets it.
use runique::prelude::*;

use super::Reading;
use base_discord::server_content::{
    channel_details::ChannelDetails,
    server::{Server, kind},
};
use base_redis::member_directory;
use base_writing::format::{IsoDate, created_at_of_id};

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownChannel {
    pub id: String,
    pub name: String,
    #[serde(rename = "type")]
    pub kind: &'static str,
    pub mention: String,
    pub topic: Option<String>,
    pub nsfw: bool,
    pub rate_limit_per_user: i64,
    pub position: i64,
    pub created_at: Option<IsoDate>,
    pub category_id: Option<String>,
    pub category_name: Option<String>,
    pub bitrate: Option<i64>,
    pub user_limit: Option<i64>,
    /// Of a voice channel only.
    pub connected_now: Option<usize>,
    pub default_auto_archive_duration: Option<i64>,
    pub is_private: bool,
    pub role_overwrites: Vec<RoleRule>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RoleRule {
    pub id: String,
    pub name: String,
    pub color: Option<String>,
    /// How many permissions.
    pub allow: usize,
    pub deny: usize,
    pub is_everyone: bool,
}

pub(super) async fn shown(
    engine: &AEngine,
    of: Reading<'_>,
    server: Option<&Server>,
    details: &ChannelDetails,
) -> ShownChannel {
    let role_overwrites: Vec<RoleRule> = details
        .rules_of_roles()
        .map(|(id, allow, deny)| {
            let role = server.and_then(|server| server.roles.iter().find(|role| role.id == id));
            RoleRule {
                id: id.to_string(),
                name: role.map_or(id, |role| role.name.as_str()).to_string(),
                color: role.map(|role| format!("#{:06x}", role.color)),
                allow,
                deny,
                // Everybody's role has the identifier of the server.
                is_everyone: id == of.guild_id,
            }
        })
        .collect();
    let connected_now = if details.kind == kind::VOICE {
        let sizes = member_directory::sizes_of_voice_channels(engine, of.guild_id).await;
        Some(sizes.get(of.channel_id).copied().unwrap_or(0))
    } else {
        None
    };
    let parent = details.parent_id.as_deref();
    let parent = server
        .zip(parent)
        .and_then(|(server, id)| server.channel(id));
    ShownChannel {
        id: of.channel_id.to_string(),
        name: details.name.clone(),
        kind: kind_named(details.kind),
        mention: format!("<#{}>", of.channel_id),
        topic: details.topic.clone(),
        nsfw: details.nsfw,
        rate_limit_per_user: details.rate_limit_per_user.unwrap_or(0),
        position: details.position,
        created_at: created_at_of_id(of.channel_id).map(IsoDate),
        category_id: parent.map(|parent| parent.id.clone()),
        category_name: parent.map(|parent| parent.name.clone()),
        bitrate: details.bitrate,
        user_limit: details.user_limit,
        connected_now,
        default_auto_archive_duration: details.default_auto_archive_duration,
        is_private: role_overwrites
            .iter()
            .any(|rule| rule.is_everyone && rule.deny > 0),
        role_overwrites,
    }
}

fn kind_named(number: u8) -> &'static str {
    match number {
        kind::ANNOUNCEMENT => "announcement",
        kind::VOICE => "voice",
        kind::STAGE => "stage",
        kind::FORUM => "forum",
        kind::MEDIA => "media",
        kind::PUBLIC_THREAD | kind::PRIVATE_THREAD | kind::ANNOUNCEMENT_THREAD => "thread",
        kind::CATEGORY => "category",
        _ => "text",
    }
}

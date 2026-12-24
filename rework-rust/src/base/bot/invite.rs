//! `/api/public/invite`: adding the bot to a server.
use reqwest::Url;
use runique::translation::t;
use runique::{
    axum::{body::Body, http},
    prelude::*,
};

use super::relay::forward_to_bot;
use crate::{
    common::web::{
        request::{non_empty, valid_discord_id},
        response::{json_error, redirect_with_cookies},
    },
    discord::rights::permissions::ADMINISTRATOR,
    settings::SETTINGS,
};

#[derive(Deserialize)]
pub struct InviteQuery {
    /// `1` from the dashboard's own links.
    #[serde(rename = "return", default, deserialize_with = "non_empty")]
    back: Option<String>,
    /// `admin` for every right.
    #[serde(default, deserialize_with = "non_empty")]
    perms: Option<String>,
    #[serde(default, deserialize_with = "valid_discord_id")]
    guild_id: Option<String>,
}

const AUTHORIZE_URL: &str = "https://discord.com/oauth2/authorize";

/// What the bot asks for, spelled out: Discord shows the list to whoever adds
/// it, and "Administrator" alone from an unknown bot scares them off.
const PERMISSIONS: u128 = permission_bits(&[
    // Setting the server up: channels, roles.
    4,  // ManageChannels
    28, // ManageRoles
    10, // ViewChannel
    // Moderation.
    1,  // KickMembers
    2,  // BanMembers
    40, // ModerateMembers
    13, // ManageMessages
    27, // ManageNicknames
    // Logs: who did what.
    7, // ViewAuditLog
    5, // ManageGuild
    // Messages: panels, announcements, tickets.
    11, // SendMessages
    38, // SendMessagesInThreads
    14, // EmbedLinks
    15, // AttachFiles
    16, // ReadMessageHistory
    6,  // AddReactions
    18, // UseExternalEmojis
    17, // MentionEveryone
    // Threads: tickets, applications.
    35, // CreatePublicThreads
    36, // CreatePrivateThreads
    34, // ManageThreads
    // Webhooks: logs, links between servers.
    29, // ManageWebhooks
    0,  // CreateInstantInvite
    30, // ManageGuildExpressions
    // Voice: temporary channels, events.
    20, // Connect
    21, // Speak
    24, // MoveMembers
    22, // MuteMembers
    23, // DeafenMembers
    33, // ManageEvents
    44, // CreateEvents
]);

const fn permission_bits(positions: &[u32]) -> u128 {
    let mut value = 0;
    let mut i = 0;
    while i < positions.len() {
        value |= 1 << positions[i];
        i += 1;
    }
    value
}

/// Sends the member to Discord's page adding the bot, then back to the
/// dashboard (`return=1`, the dashboard's own links). The website's links also
/// measure where visitors come from: the bot still answers them.
pub async fn invite(Query(asked): Query<InviteQuery>, request: http::Request<Body>) -> Response {
    if asked.back.as_deref() != Some("1") {
        return forward_to_bot(request).await;
    }
    if SETTINGS.discord_client_id.is_empty() {
        return json_error(
            StatusCode::SERVICE_UNAVAILABLE,
            &t("api.invite_unavailable"),
        );
    }

    let permissions = if asked.perms.as_deref() == Some("admin") {
        ADMINISTRATOR
    } else {
        PERMISSIONS
    };
    let permissions = permissions.to_string();
    let mut query = vec![
        ("client_id", SETTINGS.discord_client_id.as_str()),
        ("permissions", permissions.as_str()),
        // Without `applications.commands`, no slash command shows up.
        ("scope", "bot applications.commands"),
    ];
    if !SETTINGS.discord_redirect_uri.is_empty() {
        query.push(("redirect_uri", SETTINGS.discord_redirect_uri.as_str()));
        query.push(("response_type", "code"));
    }
    if let Some(guild_id) = &asked.guild_id {
        query.push(("guild_id", guild_id));
        query.push(("disable_guild_select", "true"));
    }
    match Url::parse_with_params(AUTHORIZE_URL, query) {
        Ok(url) => redirect_with_cookies(url.as_str(), &[]),
        Err(_) => StatusCode::INTERNAL_SERVER_ERROR.into_response(),
    }
}

//! `GET /api/dashboard/guilds/{guild_id}/channel-links/invites`: the codes
//! the server made for another one to join a bridge between channels. The bot reads
//! them when one is given to its command.
use std::fmt::Write;

use runique::{
    aliases::ADb,
    chrono::TimeDelta,
    prelude::{Serialize, serde_json::Value, *},
};

use super::channel_links::{bridge::Bridge, server_invitations};
use base_database::db::now;
use base_discord::server_content::channels;

use base_web::{request::JsonBody, response::Failure};
use base_writing::{
    format::iso_date,
    sent_values::{is_truthy, text},
};
use entities_channels::channel_link_invite::{
    self as invite, ChannelLinkDirection, ChannelLinkMemberMode, ChannelLinkRelayMode,
};
use guild_core::{
    access::{InGuild, Own},
    features::sections::{self, Sections},
};

/// The module, and its section.
const CHANNEL_LINKS: &str = "channel_links";
/// The page shows the latest codes only.
const MOST_INVITES: u64 = 50;
/// The servers one code lets in, at the most.
const MOST_USES: i64 = 25;
const LASTS: TimeDelta = TimeDelta::minutes(30);

/// Refuses a server where the bridges are off, and a member whose role hides
/// the section.
pub(crate) async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, CHANNEL_LINKS)
        .await?
        .rights(CHANNEL_LINKS);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(())
    } else {
        Err(sections::closed(CHANNEL_LINKS))
    }
}

/// The same, and refuses who may not change the bridges.
pub(super) async fn enter_to_change(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    enter(db, member).await?;
    if member.access.can_manage_settings() {
        Ok(())
    } else {
        Err(sections::admins_only())
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    // A code names a channel of the server it was made on, even in a network.
    let invites = search!(
        invite::Entity => GuildId eq member.guild_id.as_str(), desc CreatedAt
    )
    .limit(MOST_INVITES)
    .all(db)
    .await?;
    let invites: Vec<_> = invites.iter().map(invite_as_json).collect();
    Ok(Json(invites).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownInvite<'a> {
    pub id: &'a str,
    pub code: &'a str,
    pub guild_id: &'a str,
    pub channel_id: &'a str,
    pub group_id: Option<&'a str>,
    pub direction: &'a str,
    pub member_mode: &'a str,
    pub relay_mode: &'a str,
    pub relay_text: bool,
    pub relay_images: bool,
    pub relay_embeds: bool,
    pub relay_reactions: bool,
    pub relay_edits: bool,
    pub relay_deletes: bool,
    pub relay_threads: bool,
    pub relay_polls: bool,
    pub relay_pins: bool,
    pub status: &'a str,
    pub expires_at: String,
    pub max_uses: i32,
    pub uses: i32,
    pub created_by_user_id: &'a str,
    pub created_at: String,
    pub updated_at: String,
}

fn invite_as_json(invite: &invite::Model) -> ShownInvite<'_> {
    ShownInvite {
        id: &invite.id,
        code: &invite.code,
        guild_id: &invite.guild_id,
        channel_id: &invite.channel_id,
        group_id: invite.group_id.as_deref(),
        direction: invite.direction.db_value(),
        member_mode: invite.member_mode.db_value(),
        relay_mode: invite.relay_mode.db_value(),
        relay_text: invite.relay_text,
        relay_images: invite.relay_images,
        relay_embeds: invite.relay_embeds,
        relay_reactions: invite.relay_reactions,
        relay_edits: invite.relay_edits,
        relay_deletes: invite.relay_deletes,
        relay_threads: invite.relay_threads,
        relay_polls: invite.relay_polls,
        relay_pins: invite.relay_pins,
        status: invite.status.db_value(),
        expires_at: iso_date(&invite.expires_at),
        max_uses: invite.max_uses,
        uses: invite.uses,
        created_by_user_id: &invite.created_by_user_id,
        created_at: iso_date(&invite.created_at),
        updated_at: iso_date(&invite.updated_at),
    }
}

fn new_code() -> Result<String, Failure> {
    let mut drawn = [0; 6];
    getrandom::fill(&mut drawn)
        .map_err(|error| DbErr::Custom(format!("code d'un pont non tiré : {error}")))?;
    Ok(drawn.iter().fold(String::new(), |mut code, byte| {
        let _ = write!(code, "{byte:02X}");
        code
    }))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct MadeInvite<'a> {
    #[serde(flatten)]
    invite: ShownInvite<'a>,
    server_invite_url: Option<String>,
}

/// Saves a code, valid for half an hour. What `asked` leaves out keeps its usual value.
pub async fn save_code(
    db: &ADb,
    asked: invite::ActiveModel,
    uses: i64,
) -> Result<invite::Model, Failure> {
    let uses = uses.clamp(1, MOST_USES);
    let code = invite::ActiveModel {
        code: Set(new_code()?),
        max_uses: Set(i32::try_from(uses).unwrap_or(1)),
        expires_at: Set(now() + LASTS),
        ..asked
    };
    Ok(code.insert(db).await?)
}

/// `POST /channel-links/invites`: a code, for a new bridge or for the one it names.
pub async fn make(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter_to_change(db, &member).await?;
    let guild_id = member.guild_id.as_str();
    let channel_id = text(sent.get("channelId"));
    if channel_id.is_empty() {
        return Err(Failure::wrong("api.channel_health_channel_required"));
    }
    if !channels::is_of_server(channel_id, guild_id).await? {
        return Err(Failure::wrong("api.choice_not_on_server"));
    }
    let group_id = text(sent.get("groupId"));
    if !group_id.is_empty() {
        Bridge::of_server(db, group_id, guild_id).await?;
    }
    let is_on = |name: &str, usual| sent.get(name).and_then(Value::as_bool).unwrap_or(usual);
    let uses = sent["maxUses"].as_i64().filter(|uses| *uses > 0);
    let made = invite::ActiveModel {
        guild_id: Set(guild_id.to_string()),
        channel_id: Set(channel_id.to_string()),
        group_id: Set((!group_id.is_empty()).then(|| group_id.to_string())),
        direction: Set(match sent["direction"].as_str() {
            Some("UNIDIRECTIONAL") => ChannelLinkDirection::Unidirectional,
            _ => ChannelLinkDirection::Bidirectional,
        }),
        member_mode: Set(match sent["memberMode"].as_str() {
            Some("SEND_ONLY") => ChannelLinkMemberMode::SendOnly,
            Some("RECEIVE_ONLY") => ChannelLinkMemberMode::ReceiveOnly,
            _ => ChannelLinkMemberMode::Both,
        }),
        relay_mode: Set(match sent["relayMode"].as_str() {
            Some("EMBED") => ChannelLinkRelayMode::Embed,
            _ => ChannelLinkRelayMode::Webhook,
        }),
        relay_text: Set(is_on("relayText", true)),
        relay_images: Set(is_on("relayImages", true)),
        relay_embeds: Set(is_on("relayEmbeds", false)),
        relay_reactions: Set(is_on("relayReactions", false)),
        relay_edits: Set(is_on("relayEdits", true)),
        relay_deletes: Set(is_on("relayDeletes", true)),
        relay_pins: Set(is_on("relayPins", true)),
        created_by_user_id: Set(member.session.user_id.clone()),
        ..Default::default()
    };
    let made = save_code(db, made, uses.unwrap_or(1)).await?;
    let server_invite_url = if is_truthy(&sent["createServerInvite"]) {
        server_invitations::with_code(db, guild_id, channel_id).await
    } else {
        None
    };
    let made = MadeInvite {
        invite: invite_as_json(&made),
        server_invite_url,
    };
    Ok((StatusCode::CREATED, Json(made)).into_response())
}

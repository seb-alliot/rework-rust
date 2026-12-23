//! `GET /api/dashboard/guilds/{guild_id}/channel-links/invites`: the codes
//! the server made for another one to join a bridge between channels.
//!
//! Making a code and the bridges themselves stay with the bot: it checks the
//! channels and its permissions on Discord.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use crate::{
    common::{format::iso_date, response::Failure},
    entities::channel_link_invite as invite,
    guild::{
        access::InGuild,
        features::sections::{self, Sections},
    },
};

/// The module, and its section.
const CHANNEL_LINKS: &str = "channel_links";
/// The page shows the latest codes only.
const MOST_INVITES: u64 = 50;

/// Refuses a server where the bridges are off, and a member whose role hides
/// the section.
pub(super) async fn enter(db: &ADb, member: &InGuild) -> Result<(), Failure> {
    let rights = Sections::of(db, member, CHANNEL_LINKS)
        .await?
        .rights(CHANNEL_LINKS);
    if member.access.can_manage_settings() || rights.can_view {
        Ok(())
    } else {
        Err(sections::closed(CHANNEL_LINKS))
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    // A code names a channel of the server it was made on, even in a network.
    let invites = invite::Entity::find()
        .filter(invite::Column::GuildId.eq(member.guild_id.as_str()))
        .order_by_desc(invite::Column::CreatedAt)
        .limit(MOST_INVITES)
        .all(db)
        .await?;
    let invites: Vec<Value> = invites.iter().map(shown).collect();
    Ok(Json(invites).into_response())
}

fn shown(invite: &invite::Model) -> Value {
    json!({
        "id": invite.id,
        "code": invite.code,
        "guildId": invite.guild_id,
        "channelId": invite.channel_id,
        "groupId": invite.group_id,
        "direction": invite.direction.db_value(),
        "memberMode": invite.member_mode.db_value(),
        "relayMode": invite.relay_mode.db_value(),
        "relayText": invite.relay_text,
        "relayImages": invite.relay_images,
        "relayEmbeds": invite.relay_embeds,
        "relayReactions": invite.relay_reactions,
        "relayEdits": invite.relay_edits,
        "relayDeletes": invite.relay_deletes,
        "relayThreads": invite.relay_threads,
        "relayPolls": invite.relay_polls,
        "relayPins": invite.relay_pins,
        "status": invite.status.db_value(),
        "expiresAt": iso_date(&invite.expires_at),
        "maxUses": invite.max_uses,
        "uses": invite.uses,
        "createdByUserId": invite.created_by_user_id,
        "createdAt": iso_date(&invite.created_at),
        "updatedAt": iso_date(&invite.updated_at),
    })
}

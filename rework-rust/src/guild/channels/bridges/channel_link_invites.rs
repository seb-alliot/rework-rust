//! `GET /api/dashboard/guilds/{guild_id}/channel-links/invites`: the codes
//! the server made for another one to join a bridge between channels.
//!
//! Making a code and the bridges themselves stay with the bot: it checks the
//! channels and its permissions on Discord.
use runique::prelude::Serialize;
use runique::{prelude::*, utils::aliases::ADb};

use base::common::{web::response::Failure, writing::format::iso_date};
use entities_channels::channel_link_invite as invite;
use guild_core::{
    access::InGuild,
    features::sections::{self, Sections},
};

/// The module, and its section.
const CHANNEL_LINKS: &str = "channel_links";
/// The page shows the latest codes only.
const MOST_INVITES: u64 = 50;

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

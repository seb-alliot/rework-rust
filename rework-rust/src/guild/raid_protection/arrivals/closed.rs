//! Those who join a server closed to newcomers, in spite of the invitations suspended.
// Bot: raidProtectionService.ts, `handleJoinDuringLock` and `handleJoinDuringRaidKick`.
use runique::prelude::*;

use super::tell_refused;
use crate::emergency::are_arrivals_closed;
use base_discord::{
    members::sanctions::kick,
    rights::{permissions::KICK_MEMBERS, reach::BotReach},
    server_content::server::{self, Member},
};
use base_web::response::Failure;
use entities_protection::raid_protection_config::Model;
use guild_core::language;
use guild_moderation::bot_texts::said;

/// The action of the raid mode that kicks who joins.
const KICK: &str = "KICK";

/// Whether the member is turned away. A bot was invited by the staff: it stays.
pub(super) async fn turn_away(
    db: &ADb,
    settings: &Model,
    member: &Member,
) -> Result<bool, Failure> {
    if member.user.bot {
        return Ok(false);
    }
    let guild_id = settings.guild_id.as_str();
    if are_arrivals_closed(settings) && settings.join_lock_kick {
        let reach = BotReach::on(guild_id).await?;
        if reach.has(KICK_MEMBERS) {
            let lang = language::spoken_on(db, guild_id).await;
            tell_refused(db, guild_id, member.id(), &settings.join_lock_message, lang).await;
            let reason = said(lang, "y2_rp_kick_lock", &[]);
            kick_or_log(guild_id, member.id(), &reason).await;
            return Ok(true);
        }
    }
    if settings.raid_mode_active && settings.anti_raid_action == KICK {
        let lang = language::spoken_on(db, guild_id).await;
        let server = server::server(guild_id).await?;
        let name = (*server).as_ref().map_or("", |server| server.name.as_str());
        let message = said(lang, "y2_rp_blocked", &[("guild", name)]);
        tell_refused(db, guild_id, member.id(), &message, lang).await;
        let reason = said(lang, "y2_rp_kick_raid", &[]);
        kick_or_log(guild_id, member.id(), &reason).await;
        return Ok(true);
    }
    Ok(false)
}

/// Who can't be kicked isn't welcomed either.
async fn kick_or_log(guild_id: &str, user_id: &str, reason: &str) {
    if let Err(error) = kick(guild_id, user_id, reason).await {
        tracing::warn!(%error, guild_id, user_id, "arrivée refusée mais non expulsée");
    }
}

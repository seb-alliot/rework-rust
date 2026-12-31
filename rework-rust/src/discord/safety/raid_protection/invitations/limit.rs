//! The most invitations a server keeps, when it chose a number: Discord refuses new ones
//! past a thousand.
// Bot: inviteControlService.ts, `enforceInviteAutoLimit`.
use runique::prelude::tracing;

use base_discord::server_content::invitations::{self, Invitation};
use base_writing::sent_values::date_in;
use entities_protection::raid_protection_config::Model;

/// Removes those in excess, the least used first, then the oldest: never `just_made`.
pub async fn enforce(settings: &Model, just_made: &str) {
    let guild_id = settings.guild_id.as_str();
    let most = settings.invite_auto_limit.unwrap_or(0);
    let Ok(most @ 1..) = usize::try_from(most) else {
        return;
    };
    let mut all = match invitations::of_server(guild_id).await {
        Ok(all) => all,
        Err(error) => {
            tracing::warn!(%error, guild_id, "invitations non lues, plafond non appliqué");
            return;
        }
    };
    let excess = all.len().saturating_sub(most);
    if excess == 0 {
        return;
    }
    all.retain(|invitation| invitation.code != just_made);
    all.sort_by_key(|invitation: &Invitation| {
        let made_at = invitation.created_at.as_deref().and_then(date_in);
        (invitation.uses.unwrap_or(0), made_at)
    });
    let reason = format!("[Kotbo] Plafond automatique de {most} invitations");
    let mut removed = 0;
    for invitation in all.iter().take(excess) {
        let code = invitation.code.as_str();
        match invitations::remove(code, &reason).await {
            Ok(()) => removed += 1,
            Err(error) => tracing::warn!(%error, guild_id, code, "invitation non supprimée"),
        }
    }
    tracing::info!(guild_id, removed, most, "invitations en trop supprimées");
}

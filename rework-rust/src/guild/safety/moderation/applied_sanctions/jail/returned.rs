//! A member in quarantine who left and comes back: leaving doesn't lift it.
// Bot: jailService.ts, `reapplyJailOnJoin`.
use runique::prelude::*;

use super::{nickname, of_member, settings_of};
use base_database::db::now;
use base_discord::{
    members::{nickname_and_voice, roles},
    rights::reach::BotReach,
    server_content::server::Member,
};
use base_web::response::Failure;
use entities_protection::member_jail::Entity;
use guild_core::{language, network::data_server_of};

/// Gives the member the role of the quarantine again, and the padlock before their name.
/// `false` for who isn't in quarantine any more.
pub async fn hold_again(db: &ADb, guild_id: &str, member: &Member) -> Result<bool, Failure> {
    let user_id = member.id();
    let data_id = data_server_of(db, guild_id, Entity).await;
    let Some(held) = of_member(db, &data_id, user_id).await? else {
        return Ok(false);
    };
    if held
        .release_at
        .is_some_and(|release_at| release_at <= now())
    {
        return Ok(false);
    }
    let Some(role_id) = settings_of(db, guild_id).await?.role_id else {
        return Ok(false);
    };
    let reach = BotReach::with_roles(guild_id, &[&role_id]).await?;
    if !reach.knows(&role_id) {
        return Ok(false);
    }
    let lang = language::spoken_on(db, guild_id).await;
    let why = lang.get("bot.x7_jail_reason_rejoin");
    if let Err(error) = roles::give(guild_id, user_id, &role_id, &why).await {
        tracing::warn!(%error, guild_id, user_id, "quarantaine non reposée au retour du membre");
    }
    // The name was lost with the departure; the one to give back stays as it was noted.
    if held.nick_locked && reach.may_rename(member) {
        let locked = nickname::locked(member.shown_name());
        let renamed = nickname_and_voice::rename(guild_id, user_id, Some(&locked), &why).await;
        if let Err(error) = renamed {
            tracing::debug!(%error, guild_id, "cadenas non reposé au retour du membre");
        }
    }
    Ok(true)
}

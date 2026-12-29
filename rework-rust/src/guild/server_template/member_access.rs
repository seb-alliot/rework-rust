//! Gives the member role to those who were there before the server was closed. The bot
//! goes on every hour with those left.
use runique::{
    prelude::*,
    translation::{Lang, t, tf},
    utils::aliases::ADb,
};

use base_database::db::read_column;
use base_discord::{
    members::roles,
    rights::{permissions::MANAGE_ROLES, reach::BotReach},
    server_content::server::{self, Member, Server},
};
use base_web::response::Failure;
use entities_protection::raid_protection_config::{Column, Entity};

/// Each is a request to Discord: beyond, the rest of the bot would wait.
const MOST_AT_ONCE: usize = 200;

/// Gives the role to all of them, and what to tell the staff when some are left without.
/// They don't go through the captcha: it wasn't there when they came.
pub async fn give_to_all(
    db: &ADb,
    guild_id: &str,
    role_id: &str,
    lang: Lang,
) -> Result<Option<String>, Failure> {
    // The role may have just been made.
    let kept = server::read_again(guild_id).await?;
    let blocked = |why: String| Ok(Some(tf("api.server_template_warn_no_access", &[why])));
    let reach = BotReach::on(guild_id).await?;
    if !reach.has(MANAGE_ROLES) {
        return blocked(t("api.server_template_no_roles").into_owned());
    }
    let find = |server: &Server| {
        let mut roles = server.roles.iter();
        roles
            .find(|role| role.id == role_id)
            .map(|role| role.name.clone())
    };
    let Some(role) = (*kept).as_ref().and_then(find) else {
        return blocked(t("api.server_template_role_gone").into_owned());
    };
    if !reach.may_give(role_id) {
        return blocked(tf("api.server_template_role_above", &[role]));
    }
    let members = match server::ask_members(guild_id).await {
        Ok(members) => members,
        Err(error) => {
            tracing::warn!(%error, guild_id, "liste des membres illisible");
            return blocked(t("api.server_template_no_members").into_owned());
        }
    };

    let unverified: Option<Option<String>> = read_column::<Entity, _>(
        db,
        Column::CaptchaUnverifiedRoleId,
        (Column::GuildId, guild_id),
    )
    .await?;
    let unverified = unverified.flatten();
    let is_due = |member: &&Member| {
        !member.user.bot
            && !member.has_role(role_id)
            // Being verified: the captcha gives it.
            && !unverified.as_deref().is_some_and(|id| member.has_role(id))
            // The staff set them aside.
            && !member.is_silenced()
    };
    let due: Vec<&Member> = members.iter().filter(is_due).collect();
    let reason = lang.get("bot.x4_memberaccess_audit_reason");
    let mut given = 0;
    for member in due.iter().take(MOST_AT_ONCE) {
        match roles::give(guild_id, member.id(), role_id, &reason).await {
            Ok(()) => given += 1,
            Err(error) => {
                let user_id = member.id();
                tracing::warn!(%error, guild_id, user_id, "rôle d'accès non donné");
            }
        }
    }
    let left = due.len().saturating_sub(MOST_AT_ONCE);
    if left == 0 {
        return Ok(None);
    }
    let counts = [given, left];
    Ok(Some(tf("api.server_template_warn_left", &counts)))
}

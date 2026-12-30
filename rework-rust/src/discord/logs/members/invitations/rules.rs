//! What an invitation asks of who uses it: not to be suspended, to be kept for them, and
//! the roles it gives (`inviteControlService.ts`, `applyInviteRulesOnJoin`).
use runique::{prelude::*, translation::Lang};

use super::Invite;
use crate::{
    journal::{self, Entry},
    members::{inviter_named, text},
};
use base_database::db::now;
use base_discord::{
    DiscordError,
    members::{roles, sanctions::kick},
    requests::messages::Embed,
    rights::reach::BotReach,
    server_content::server::{self, Member},
};
use base_discord_people::identities::any_avatar_of;
use base_writing::format::iso_date;
use discord_shared::language::said_with;
use entities_measures::{guild_invite as saved, suspended_inviter as inviter};
use guild_raid_protection::invites::new_invitation::SENSITIVE;

const BLOCKED: u32 = 0xd9_0429;
const PICTURE: u16 = 256;

/// Whether the newcomer may stay; who may is given the roles of the invitation.
pub async fn let_in(
    db: &ADb,
    lang: Lang,
    (guild, guild_id): (u64, &str),
    member: &Member,
    invite: &Invite,
) -> bool {
    let user_id = member.id();
    let code = invite.code.as_str();
    let rules = match search!(saved::Entity => Code eq code).first(db).await {
        Ok(rules) => rules,
        Err(error) => {
            tracing::warn!(%error, guild_id, code, "règles de l'invitation illisibles");
            None
        }
    };

    let is_suspended = rules.as_ref().is_some_and(|rules| rules.is_suspended);
    let why = match reason_against(db, lang, guild_id, invite).await {
        Some(why) => Some(why),
        None => is_suspended.then(|| text(lang, "invite_suspended")),
    };
    if let Some(why) = why {
        tracing::info!(guild_id, user_id, why, "arrivée refusée");
        let reason = said_with(lang, "y5_advancedLogs_kick_reason", &[("reason", &why)]);
        if let Err(error) = kick(guild_id, user_id, &reason).await {
            tracing::error!(%error, guild_id, user_id, "membre refusé non expulsé");
            return true;
        }
        tell_blocked(db, lang, (guild, guild_id), member, invite, why).await;
        return false;
    }

    let Some(rules) = rules.filter(|rules| rules.guild_id == guild_id) else {
        return true;
    };
    let allowed = rules.allowed_user_ids.unwrap_or_default();
    if !allowed.is_empty() && !allowed.iter().any(|id| id == user_id) {
        let reason = format!("[Kotbo] Invitation {code} réservée à d'autres comptes");
        let kicked = kick(guild_id, user_id, &reason).await;
        if let Err(error) = &kicked {
            tracing::warn!(%error, guild_id, user_id, code, "invitation réservée, non expulsé");
        }
        return kicked.is_err();
    }
    let role_ids = rules.join_role_ids.unwrap_or_default();
    if let Err(error) = give_roles(guild_id, user_id, &role_ids, code).await {
        tracing::warn!(%error, guild_id, user_id, code, "rôles de l'invitation non posés");
    }
    true
}

/// Why the server no longer takes those this inviter brings.
async fn reason_against(db: &ADb, lang: Lang, guild_id: &str, invite: &Invite) -> Option<String> {
    let user_id = invite.inviter_id()?;
    let found = search!(inviter::Entity => GuildId eq guild_id, UserId eq user_id);
    match found.first(db).await {
        Ok(suspended) => {
            let reason = suspended?.reason.filter(|reason| !reason.is_empty());
            Some(reason.unwrap_or_else(|| text(lang, "inviter_suspended")))
        }
        Err(error) => {
            tracing::warn!(%error, guild_id, user_id, "suspension de l'inviteur illisible");
            None
        }
    }
}

/// Looked at again here: a role may have gained rights since it was chosen. One by one:
/// other roles are given on arrival at the same time.
async fn give_roles(
    guild_id: &str,
    user_id: &str,
    role_ids: &[String],
    code: &str,
) -> Result<(), DiscordError> {
    if role_ids.is_empty() {
        return Ok(());
    }
    let (server, reach) = tokio::try_join!(server::server(guild_id), BotReach::on(guild_id))?;
    let roles = (*server).iter().flat_map(|server| &server.roles);
    let given = roles.filter(|role| {
        role_ids.contains(&role.id) && reach.may_give(&role.id) && !role.grants(SENSITIVE)
    });
    let given: Vec<&str> = given.map(|role| role.id.as_str()).collect();
    let reason = format!("[Kotbo] Rôles de l'invitation {code}");
    for role_id in given {
        roles::give(guild_id, user_id, role_id, &reason).await?;
    }
    Ok(())
}

async fn tell_blocked(
    db: &ADb,
    lang: Lang,
    (guild, guild_id): (u64, &str),
    member: &Member,
    invite: &Invite,
    why: String,
) {
    let tag = member.user.tag();
    let about = [("tag", tag.as_str()), ("id", member.id())];
    let inviter = invite.inviter.as_ref();
    let creator = inviter_named(
        lang,
        invite.inviter_id(),
        inviter.map(|inviter| inviter.tag.as_str()),
    );
    let creator_id = invite.inviter_id().map(|id| format!("`{id}`"));
    let creator_id = creator_id.unwrap_or_else(|| text(lang, "unknown"));
    let embed = Embed {
        title: text(lang, "blocked_title"),
        color: BLOCKED,
        thumbnail: Some(any_avatar_of(guild_id, member, PICTURE)),
        description: Some(said_with(lang, "y5_advancedLogs_blocked_desc", &about)),
        fields: vec![
            (text(lang, "block_reason"), why, false),
            (text(lang, "used_code"), format!("`{}`", invite.code), true),
            (text(lang, "invite_creator"), creator, true),
            (text(lang, "creator_id_long"), creator_id, true),
        ],
        footer: Some("Kotbo Security Suite".to_string()),
        timestamp: iso_date(&now()),
        ..Embed::default()
    };
    let entry = Entry {
        guild,
        channel: None,
        kind: "member_join",
        embed,
        by: None,
        buttons: Vec::new(),
        files: Vec::new(),
    };
    journal::tell(db, lang, entry).await;
}

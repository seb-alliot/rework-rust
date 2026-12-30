//! The invitations the members make: suspended in an emergency, for one person only,
//! approved by the staff, or too many at once.
// Bot: inviteGuardService.ts, `handleInviteCreate`; inviteControlService.ts.
mod created;
pub mod decisions;
mod limit;
mod recent;

use runique::prelude::{DbErr, tokio, tracing};
use twilight_model::gateway::event::Event;

use crate::{refused, settings};
use base_discord::{DiscordError, rights::permissions::ADMINISTRATOR, server_content::server};
use created::Created;
use discord_shared::{failures::Failed, module::Heard};
use entities_protection::raid_protection_config::Model;
use guild_core::language;

/// The request follows both.
pub const APPROVE: &str = "rprot:invite_approve:";
pub const REJECT: &str = "rprot:invite_reject:";

pub async fn on_creation(heard: &Heard) -> Result<(), Failed> {
    let Event::InviteCreate(invite) = &heard.event else {
        return Ok(());
    };
    let db = &heard.engine.db;
    let guild_id = invite.guild_id.to_string();
    let Some(settings) = settings::read(db, &guild_id).await? else {
        return Ok(());
    };
    // Nobody made the one of a widget; those of the bot are always allowed.
    let creator_id = invite.inviter.as_ref().map(|user| user.id.to_string());
    if settings.invite_guard_enabled
        && let Some(creator_id) = creator_id
        && creator_id != server::bot_id().await.map_err(refused)?
    {
        let created = Created {
            db,
            settings: &settings,
            creator_id: &creator_id,
            invite,
            lang: language::spoken_on(db, &guild_id).await,
        };
        judge(created).await?;
    }
    limit::enforce(&settings, &invite.code).await;
    Ok(())
}

async fn judge(created: Created<'_>) -> Result<(), DbErr> {
    let settings = created.settings;
    if settings.invite_emergency_enabled {
        created.refuse_in_emergency().await;
        return Ok(());
    }
    let is_exempt = is_exempt(settings, created.creator_id).await;
    let is_exempt = is_exempt.unwrap_or_else(|error| {
        let guild_id = settings.guild_id.as_str();
        tracing::warn!(%error, guild_id, "créateur d'une invitation illisible");
        false
    });
    if is_exempt {
        return Ok(());
    }
    // Those removed next count too.
    if let Some(count) = recent::too_many(settings, created.creator_id) {
        created.tell_of_too_many(count).await;
    }
    if settings.invite_require_unitary && created.invite.max_uses != 1 {
        created.refuse_for_many().await;
    } else if settings.invite_validation_enabled {
        created.ask_the_staff().await?;
    }
    Ok(())
}

/// The administrators, and who has one of the roles chosen.
async fn is_exempt(settings: &Model, user_id: &str) -> Result<bool, DiscordError> {
    let guild_id = settings.guild_id.as_str();
    let (server, member) =
        tokio::try_join!(server::server(guild_id), server::member(guild_id, user_id),)?;
    let (Some(server), Some(member)) = ((*server).as_ref(), (*member).as_ref()) else {
        return Ok(false);
    };
    let mut roles = settings.invite_bypass_role_ids.iter().flatten();
    Ok(server.grants(member, ADMINISTRATOR) || roles.any(|role| member.has_role(role)))
}

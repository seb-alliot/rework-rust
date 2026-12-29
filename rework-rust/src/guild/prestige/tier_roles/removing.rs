//! `DELETE /ranked/tier-roles`: removes from Discord the roles of all the tiers, those
//! an administrator picked included.
use runique::{prelude::*, translation::t};

use super::{asked_by, reasons, under_way_key};
use crate::{
    Doing,
    change_settings::{ListedRole, listed_roles, tied_roles},
    enter,
};
use base_cache::shared_with_bot::forget_server_at_once;
use base_discord::{
    rights::{permissions::MANAGE_ROLES, reach::BotReach},
    server_content::{role_changes, server},
};
use base_web::response::Failure;
use entities_progression::ranked_tier_role::{Column, Entity};
use guild_core::{
    access::Own,
    journal,
    provisioning::{UnderWay, to_the_end},
};

/// What was removed.
#[derive(Default, Serialize)]
pub struct Removed {
    pub deleted: usize,
    /// The tiers whose role was gone already.
    pub cleared: usize,
    /// The roles the bot can't remove, which stay tied to their tier.
    pub failed: usize,
    pub error: Option<&'static str>,
}

impl Removed {
    fn nothing(error: &'static str) -> Self {
        Self {
            error: Some(error),
            ..Self::default()
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct RemovedAnswer {
    #[serde(flatten)]
    pub removed: Removed,
    pub tier_roles: Vec<ListedRole>,
}

pub async fn remove_all(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Removing).await?;
    let guild_id = member.guild_id.clone();
    let Some(under_way) = UnderWay::start(&under_way_key(&guild_id)) else {
        let why = t("api.ranked_tier_roles_changing");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    };
    let of_work = engine.clone();
    let removed = to_the_end(async move {
        let _under_way = under_way;
        let by = asked_by(&member);
        let reason = format!("Rôles de palier supprimés depuis le dashboard par {by}");
        let removed = remove_tied(&of_work, &member.guild_id, &reason).await?;
        if removed.deleted > 0 || removed.cleared > 0 {
            let Removed {
                deleted,
                cleared,
                failed,
                ..
            } = removed;
            let details = format!(
                "{deleted} rôles supprimés, {cleared} associations orphelines retirées, {failed} en échec"
            );
            let action = "Suppression des rôles de palier du prestige";
            journal::note_by_hand(&of_work.db, &member, "Prestige", action, &details).await;
        }
        Ok(removed)
    })
    .await?;
    let status = if removed.error.is_some() {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    };
    let tier_roles = listed_roles(&engine.db, &guild_id).await?;
    let answer = RemovedAnswer {
        removed,
        tier_roles,
    };
    Ok((status, Json(answer)).into_response())
}

async fn remove_tied(engine: &AEngine, guild_id: &str, reason: &str) -> Result<Removed, Failure> {
    let db = &engine.db;
    // Asked now: a role that exists and isn't seen would only be untied.
    let server = server::read_again(guild_id).await?;
    let Some(server) = server.as_ref() else {
        return Ok(Removed::nothing(reasons::NO_SERVER));
    };
    let reach = BotReach::on(guild_id).await?;
    if !reach.has(MANAGE_ROLES) {
        return Ok(Removed::nothing(reasons::NO_RIGHT));
    }
    let tied = tied_roles(db, guild_id).await?;
    if tied.is_empty() {
        return Ok(Removed::nothing(reasons::NO_ROLE));
    }

    let mut removed = Removed::default();
    let mut untied: Vec<String> = Vec::new();
    for (tier_key, role_id) in tied {
        if !server.roles.iter().any(|role| role.id == role_id) {
            removed.cleared += 1;
            untied.push(tier_key);
            continue;
        }
        if !reach.may_give(&role_id) {
            removed.failed += 1;
            continue;
        }
        match role_changes::remove(guild_id, &role_id, reason).await {
            Ok(()) => {
                removed.deleted += 1;
                untied.push(tier_key);
            }
            Err(error) => {
                tracing::warn!(%error, guild_id, role_id, "rôle de palier non supprimé");
                removed.failed += 1;
            }
        }
    }
    // Those that stay on Discord stay tied: nothing else would name them.
    if !untied.is_empty() {
        Entity::delete_many()
            .filter(Column::GuildId.eq(guild_id))
            .filter(Column::TierKey.is_in(untied))
            .exec(db)
            .await?;
        forget_server_at_once(engine, guild_id).await;
    }
    Ok(removed)
}

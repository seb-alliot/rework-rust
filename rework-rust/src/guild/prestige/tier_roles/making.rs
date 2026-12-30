//! `POST /ranked/tier-roles/provision`: makes the roles the tiers lack. It can be asked
//! again after tiers were added: a tier whose role still exists keeps it.
use runique::{prelude::*, translation::t};

use super::{asked_by, reasons, tie, turn_on, under_way_key};
use crate::{
    Doing,
    change_settings::{ListedRole, forget_ranking, listed_roles, tied_roles},
    enter,
    ladder::{self, Tier},
};
use base_database::ranked_settings;
use base_discord::{
    rights::{
        permissions::MANAGE_ROLES,
        reach::{BotReach, by_height},
    },
    server_content::{
        role_changes::{self, RoleSettings},
        server::{self, Role},
    },
};
use base_web::response::Failure;
use entities_progression::ranked_config;
use guild_core::{
    access::Own,
    network::data_server_of,
    provisioning::{UnderWay, check_not_in_a_row, to_the_end},
};
use runique::sea_orm::TransactionTrait;

/// Discord's own limit, those of the bots included.
const MOST_ROLES: usize = 250;

/// What was made.
#[derive(Default, Serialize)]
pub struct Made {
    pub created: usize,
    /// The tiers whose role was there already.
    pub kept: usize,
    pub failed: usize,
    pub error: Option<&'static str>,
}

impl Made {
    fn nothing(error: &'static str) -> Self {
        Self {
            error: Some(error),
            ..Self::default()
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MadeAnswer {
    #[serde(flatten)]
    pub made: Made,
    pub tier_roles: Vec<ListedRole>,
}

pub async fn make(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
) -> Result<Response, Failure> {
    enter(&engine.db, &member, Doing::Writing).await?;
    check_not_in_a_row(&member)?;
    let guild_id = member.guild_id.clone();
    let Some(under_way) = UnderWay::start(&under_way_key(&guild_id)) else {
        let why = t("api.ranked_tier_roles_changing");
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    };
    let by = asked_by(&member);
    let reason = format!("Rôles de palier créés depuis le dashboard par {by}");
    let (of_work, id) = (engine.clone(), guild_id.clone());
    let made = to_the_end(async move {
        let _under_way = under_way;
        make_missing(&of_work, &id, &reason).await
    })
    .await?;
    let status = if made.error.is_some() {
        StatusCode::BAD_REQUEST
    } else {
        StatusCode::OK
    };
    let tier_roles = listed_roles(&engine.db, &guild_id).await?;
    Ok((status, Json(MadeAnswer { made, tier_roles })).into_response())
}

async fn make_missing(engine: &AEngine, guild_id: &str, reason: &str) -> Result<Made, Failure> {
    let db = &engine.db;
    // Asked now: a role that exists and isn't seen would be made twice.
    let server = server::read_again(guild_id).await?;
    let Some(server) = server.as_ref() else {
        return Ok(Made::nothing(reasons::NO_SERVER));
    };
    if !BotReach::on(guild_id).await?.has(MANAGE_ROLES) {
        return Ok(Made::nothing(reasons::NO_RIGHT));
    }

    let data_id = data_server_of(db, guild_id, ranked_config::Entity).await;
    let settings = ranked_settings::settings(db, &data_id).await?;
    let tiers = ladder::in_force(settings.as_ref());
    let mut role_of: HashMap<String, String> =
        tied_roles(db, guild_id).await?.into_iter().collect();
    let has_role = |tier: &&Tier| {
        let role_id = role_of.get(&tier.key);
        role_id.is_some_and(|id| server.roles.iter().any(|role| role.id == *id))
    };
    let missing: Vec<&Tier> = tiers.iter().filter(|tier| !has_role(tier)).collect();
    let mut made = Made {
        kept: tiers.len() - missing.len(),
        ..Made::default()
    };
    // Refused at once: half a ladder would be left on the server.
    if !missing.is_empty() && server.roles.len() + missing.len() > MOST_ROLES {
        made.failed = missing.len();
        made.error = Some(reasons::TOO_MANY_ROLES);
        return Ok(made);
    }

    // From the top down: Discord puts each new role at the bottom.
    for tier in missing.into_iter().rev() {
        let settings = RoleSettings {
            name: Some(tier.name.clone()),
            // A badge: it opens nothing, and nobody can call it.
            permissions: Some(0),
            color: u32::from_str_radix(tier.color.trim_start_matches('#'), 16).ok(),
            hoist: Some(false),
            mentionable: Some(false),
            ..RoleSettings::default()
        };
        match role_changes::create(guild_id, &settings, reason).await {
            Ok(role_id) => {
                tie(db, guild_id, &tier.key, &role_id).await?;
                role_of.insert(tier.key.clone(), role_id);
                made.created += 1;
            }
            Err(error) => {
                tracing::warn!(%error, guild_id, tier = tier.key, "rôle de palier non créé");
                made.failed += 1;
            }
        }
    }
    if made.created > 0 {
        put_in_order(guild_id, &tiers, &role_of, reason).await;
        let transaction = db.begin().await?;
        turn_on(&transaction, guild_id, &data_id, settings.as_ref()).await?;
        transaction.commit().await?;
        forget_ranking(engine, guild_id, &data_id).await;
    }
    let Made {
        created,
        kept,
        failed,
        ..
    } = made;
    tracing::info!(guild_id, created, kept, failed, "rôles de palier créés");
    Ok(made)
}

/// Puts the roles of the tiers in the order of the ladder, in the places they already
/// take: the rest of the list doesn't move. A tier added later would else be under those
/// it is above of.
async fn put_in_order(
    guild_id: &str,
    tiers: &[Tier],
    role_of: &HashMap<String, String>,
    reason: &str,
) {
    // A new role moves all those above it.
    let server = match server::read_again(guild_id).await {
        Ok(server) => server,
        Err(error) => {
            tracing::warn!(%error, guild_id, "rôles de palier non rangés");
            return;
        }
    };
    let Some(server) = server.as_ref() else {
        return;
    };
    let mut in_order: Vec<&Role> = server.roles.iter().collect();
    in_order.sort_by(|a, b| by_height(a, b));
    // Counted, not read: several new roles share the place Discord gives.
    let place_of = |role_id: &str| in_order.iter().position(|role| role.id == role_id);
    // The lowest tier first.
    let placed: Vec<(&str, i64)> = tiers
        .iter()
        .filter_map(|tier| role_of.get(&tier.key))
        .filter_map(|role_id| Some((role_id.as_str(), place_of(role_id)? as i64)))
        .collect();
    let mut places: Vec<i64> = placed.iter().map(|(_, place)| *place).collect();
    places.sort_unstable();
    let wanted: Vec<(&str, i64)> = placed
        .iter()
        .zip(places)
        .map(|((role_id, _), place)| (*role_id, place))
        .collect();
    if wanted == placed {
        return;
    }
    // The roles are there: their order changes nothing they do.
    if let Err(error) = role_changes::place_several(guild_id, &wanted, reason).await {
        tracing::warn!(%error, guild_id, "rôles de palier non rangés");
    }
}

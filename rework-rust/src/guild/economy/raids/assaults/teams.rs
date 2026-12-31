//! The team of who strikes, and its place in the raid.
use runique::prelude::*;
use runique::sea_orm::DatabaseTransaction;

use base_database::db::read_column;
use base_redis::role_sizes;
use entities_community_life::clan;
use entities_games::{
    rpg_profile as player,
    rpg_raid::Model as Raid,
    rpg_raid_team::{ActiveModel, Entity, Model as Engaged},
};
use guild_progression::{
    characters::GUILDS,
    players::Playing,
    quests::teams::Team,
    refusals::{Refusal, Stopped},
};
use guild_rpg::raids::stakes::RaidHealth;

pub(super) trait Reserve {
    /// How the health to bring down follows the size of a team.
    fn health(&self) -> RaidHealth;
}

impl Reserve for Raid {
    fn health(&self) -> RaidHealth {
        RaidHealth {
            per_member: self.health_per_member,
            floor: self.health_floor,
            cap: self.health_cap,
        }
    }
}

/// How many members `team` has when it isn't in the raid yet; `None` once it is, its size
/// being frozen.
pub(super) async fn size_to_freeze(
    player: &impl Playing,
    raid: &Raid,
    team: &Team,
) -> Result<Option<i32>, Stopped> {
    let db = player.db();
    let engaged = search!(Entity => RaidId eq raid.id.as_str(), TeamKey eq team.key.as_str())
        .count(db)
        .await?;
    if engaged > 0 {
        return Ok(None);
    }
    let size = if raid.team_mode == GUILDS {
        let members = search!(player::Entity =>
            GuildId eq player.data_id(), RpgGuildId eq team.key.as_str());
        i64::try_from(members.count(db).await?).unwrap_or(i64::MAX)
    } else {
        clan_size(player, &team.key).await?
    };
    Ok(Some(i32::try_from(Ord::max(1, size)).unwrap_or(i32::MAX)))
}

// Bot: `resolveRpgTeam` fell back on the members already seen, 1 at worst, and the team kept
// that size for the whole raid. Without the true one, nobody engages the team.
async fn clan_size(player: &impl Playing, clan_id: &str) -> Result<i64, Stopped> {
    let guild_id = player.guild_id();
    let owner = (clan::Column::Id, clan_id);
    let role_id =
        read_column::<clan::Entity, String>(player.db(), clan::Column::RoleId, owner).await?;
    let sizes = role_sizes::of_server(player.engine(), guild_id)
        .await
        .inspect_err(|error| {
            tracing::warn!(%error, guild_id, "effectif des clans illisible, assaut refusé");
        });
    // Who strikes has the role: when it isn't counted, the count is older than the role.
    let size = role_id
        .zip(sizes.ok())
        .and_then(|(role_id, sizes)| sizes.get(&role_id).copied());
    size.ok_or_else(|| Refusal::of("y2_raid_team_failed", &[]).into())
}

/// The team in the raid, held until the transaction ends. `size` engages it.
pub(super) async fn hold(
    transaction: &DatabaseTransaction,
    raid: &Raid,
    team: &Team,
    size: Option<i32>,
) -> Result<Engaged, DbErr> {
    if let Some(size) = size {
        let health = raid.health().of_team(size);
        let row = ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            raid_id: Set(raid.id.clone()),
            team_key: Set(team.key.clone()),
            team_name: Set(team.name.clone()),
            member_count: Set(size),
            total_health: Set(health),
            remaining_health: Set(health),
            ..Default::default()
        };
        // Two members who strike first together: the second one joins the team of the first.
        Entity::insert_many([row])
            .on_conflict_do_nothing()
            .exec_without_returning(transaction)
            .await?;
    }
    search!(Entity => RaidId eq raid.id.as_str(), TeamKey eq team.key.as_str())
        .into_select()
        .lock_exclusive()
        .one(transaction)
        .await?
        .ok_or_else(|| DbErr::RecordNotFound(format!("rpg_raid_teams {} {}", raid.id, team.key)))
}

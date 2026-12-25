//! What a quest may depend on.
use runique::{prelude::*, utils::aliases::ADb};

use super::unknown;
use crate::{
    definition::{Definition, RPG_GUILD},
    refused,
};
use base::common::{database::db::read_column, web::response::Failure};
use entities_games::{
    economy_config,
    rpg_quest::{Column, Entity, RpgQuestScope},
};
use entities_servers::guild;

/// The giveaways a quest may enter its members in.
pub(super) const MOST_GIVEAWAYS: u64 = 50;

/// The servers of a network share their quests: each of them may change them. The
/// bot only let the main one.
pub(super) async fn check_owner(db: &ADb, data_id: &str, id: &str) -> Result<(), Failure> {
    let owner = read_column::<Entity, String>(db, Column::GuildId, (Column::Id, id)).await?;
    match owner {
        Some(owner) if owner == data_id => Ok(()),
        Some(_) => Err(refused(StatusCode::FORBIDDEN, "api.quest_elsewhere")),
        None => Err(unknown()),
    }
}

/// The quest to finish before must exist, and not wait for this one: neither
/// would ever open.
pub(super) async fn check_prerequisite(
    db: &ADb,
    guild_id: &str,
    quest: &Definition,
    id: Option<&str>,
) -> Result<(), Failure> {
    let Some(Some(before)) = &quest.prerequisite else {
        return Ok(());
    };
    if Some(before.as_str()) == id {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.quest_requires_itself",
        ));
    }
    let waits_for = Entity::find()
        .select_only()
        .column(Column::PrerequisiteQuestId)
        .filter(Column::Id.eq(before.as_str()))
        .filter(Column::GuildId.eq(guild_id))
        .into_tuple::<Option<String>>()
        .one(db)
        .await?;
    let Some(waits_for) = waits_for else {
        return Err(refused(
            StatusCode::NOT_FOUND,
            "api.quest_prerequisite_missing",
        ));
    };
    if id.is_some() && waits_for.as_deref() == id {
        return Err(refused(
            StatusCode::CONFLICT,
            "api.quest_prerequisite_loops",
        ));
    }
    Ok(())
}

/// Without clans or guilds, a team's quest would never count anything.
pub(super) async fn check_team(
    db: &ADb,
    guild_id: &str,
    data_id: &str,
    quest: &Definition,
) -> Result<(), Failure> {
    if quest.scope != RpgQuestScope::Team {
        return Ok(());
    }
    let (are_teams_on, why) = if quest.team_mode == RPG_GUILD {
        let on = read_column::<economy_config::Entity, bool>(
            db,
            economy_config::Column::GuildsEnabled,
            (economy_config::Column::GuildId, data_id),
        );
        (on.await?, "api.quest_needs_guilds")
    } else {
        let on = read_column::<guild::Entity, bool>(
            db,
            guild::Column::ClansEnabled,
            (guild::Column::Id, guild_id),
        );
        (on.await?, "api.quest_needs_clans")
    };
    if are_teams_on != Some(true) {
        return Err(refused(StatusCode::CONFLICT, why));
    }
    Ok(())
}

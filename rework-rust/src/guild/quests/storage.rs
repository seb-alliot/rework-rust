//! The quests in the database.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, Condition, Iterable, SqlErr, TransactionTrait};

use super::{
    definition::{Definition, RPG_GUILD},
    refused,
};
use crate::{
    common::{
        db::{now, read_column},
        format::iso_date,
        response::Failure,
    },
    entities::{
        economy_config, giveaway, guild, rpg_item,
        rpg_quest::{ActiveModel, Column, Entity, Model, RpgQuestObjective, RpgQuestScope},
        rpg_quest_progress as progress,
    },
    guild::network::data_server,
};

/// The giveaways a quest may enter its members in.
const MOST_GIVEAWAYS: u64 = 50;

/// The server's quests, and what the form of a quest offers.
pub async fn all(db: &ADb, guild_id: &str) -> Result<Value, DbErr> {
    let guild_id = data_server(db, guild_id).await;
    let guild_id = guild_id.as_str();
    let quests = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .order_by_asc(Column::Scope)
        .order_by_asc(Column::Name)
        .all(db);
    let participants = progress::Entity::find()
        .select_only()
        .column(progress::Column::QuestId)
        .column_as(progress::Column::Id.count(), "participants")
        .filter(progress::Column::GuildId.eq(guild_id))
        .group_by(progress::Column::QuestId)
        .into_tuple::<(String, i64)>()
        .all(db);
    // A team's quest is paid once for the team: only the others count here.
    let claimed = progress::Entity::find()
        .select_only()
        .column_as(progress::Column::Completions.sum(), "claimed")
        .filter(progress::Column::GuildId.eq(guild_id))
        .filter(progress::Column::TeamKey.eq(""))
        .into_tuple::<Option<i64>>()
        .one(db);
    let giveaways = giveaway::Entity::find()
        .select_only()
        .columns([giveaway::Column::Id, giveaway::Column::Prize])
        .filter(giveaway::Column::GuildId.eq(guild_id))
        .filter(giveaway::Column::Ended.eq(false))
        .filter(giveaway::Column::EndsAt.gt(now()))
        .order_by_asc(giveaway::Column::EndsAt)
        .limit(MOST_GIVEAWAYS)
        .into_tuple::<(String, String)>()
        .all(db);
    // Those of the bot belong to no server.
    let items = rpg_item::Entity::find()
        .select_only()
        .columns([
            rpg_item::Column::Id,
            rpg_item::Column::Name,
            rpg_item::Column::Emoji,
        ])
        .filter(
            Condition::any()
                .add(rpg_item::Column::GuildId.is_null())
                .add(rpg_item::Column::GuildId.eq(guild_id)),
        )
        .order_by_asc(rpg_item::Column::Name)
        .into_tuple::<(String, String, String)>()
        .all(db);
    let (quests, participants, claimed, giveaways, items) =
        tokio::try_join!(quests, participants, claimed, giveaways, items)?;

    let participants: HashMap<String, i64> = participants.into_iter().collect();
    let definitions: Vec<Value> = quests
        .iter()
        .map(|quest| {
            let mut shown = shown(quest);
            shown["participants"] = participants.get(&quest.id).copied().unwrap_or(0).into();
            shown
        })
        .collect();
    let giveaways: Vec<Value> = giveaways
        .into_iter()
        .map(|(id, prize)| json!({ "id": id, "prize": prize }))
        .collect();
    let items: Vec<Value> = items
        .into_iter()
        .map(|(id, name, emoji)| json!({ "id": id, "name": name, "emoji": emoji }))
        .collect();
    Ok(json!({
        "definitions": definitions,
        "totalClaimed": claimed.flatten().unwrap_or(0),
        "objectives": RpgQuestObjective::iter().collect::<Vec<_>>(),
        "giveaways": giveaways,
        "items": items,
    }))
}

/// A quest as the dashboard reads it.
pub fn shown(quest: &Model) -> Value {
    json!({
        "id": quest.id,
        "guildId": quest.guild_id,
        "name": quest.name,
        "description": quest.description,
        "emoji": quest.emoji,
        "objective": quest.objective,
        "target": quest.target,
        "scope": quest.scope,
        "teamMode": quest.team_mode,
        "repeatable": quest.repeatable,
        "windowHours": quest.window_hours,
        "rewardCoins": quest.reward_coins,
        "rewardXp": quest.reward_xp,
        "rewardClanPoints": quest.reward_clan_points,
        "enabled": quest.enabled,
        "conditions": quest.conditions,
        "rewards": quest.rewards,
        "prerequisiteQuestId": quest.prerequisite_quest_id,
        "activeFrom": quest.active_from.as_ref().map(iso_date),
        "activeUntil": quest.active_until.as_ref().map(iso_date),
        "createdAt": iso_date(&quest.created_at),
        "updatedAt": iso_date(&quest.updated_at),
    })
}

pub async fn find(db: &ADb, guild_id: &str, id: &str) -> Result<Model, Failure> {
    Entity::find()
        .filter(Column::Id.eq(id))
        .filter(Column::GuildId.eq(data_server(db, guild_id).await))
        .one(db)
        .await?
        .ok_or_else(unknown)
}

/// Writes the quest `id`, or a new one.
pub async fn save(
    db: &ADb,
    guild_id: &str,
    quest: Definition,
    id: Option<&str>,
) -> Result<Model, Failure> {
    let data_id = data_server(db, guild_id).await;
    let name = quest.name.clone();
    let mut twin = Entity::find()
        .select_only()
        .column(Column::Id)
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::Name.eq(name.as_str()));
    if let Some(id) = id {
        twin = twin.filter(Column::Id.ne(id));
    }
    if twin.into_tuple::<String>().one(db).await?.is_some() {
        return Err(name_taken(&name));
    }
    check_prerequisite(db, &data_id, &quest, id).await?;
    if let (Some(Some(from)), Some(Some(until))) = (quest.active_from, quest.active_until)
        && until <= from
    {
        return Err(refused(StatusCode::BAD_REQUEST, "api.quest_dates_reversed"));
    }
    check_team(db, guild_id, &data_id, &quest).await?;

    let columns = quest.into_columns();
    let saved = if let Some(id) = id {
        check_owner(db, &data_id, id).await?;
        let row = ActiveModel {
            id: Unchanged(id.to_string()),
            ..columns
        };
        row.update(db).await
    } else {
        let row = ActiveModel {
            guild_id: Set(data_id),
            ..columns
        };
        row.insert(db).await
    };
    saved.map_err(|error| match error.sql_err() {
        // Written by another request since the check.
        Some(SqlErr::UniqueConstraintViolation(_)) => Failure::Refused(
            StatusCode::CONFLICT,
            json!({ "error": tf("api.quest_name_taken", &[&name]), "code": "duplicate" }),
        ),
        _ => error.into(),
    })
}

pub async fn remove(db: &ADb, guild_id: &str, id: &str) -> Result<(), Failure> {
    let data_id = data_server(db, guild_id).await;
    check_owner(db, &data_id, id).await?;
    let transaction = db.begin().await?;
    Entity::delete_many()
        .filter(Column::Id.eq(id))
        .exec(&transaction)
        .await?;
    // The quests that asked for it would stay locked forever.
    Entity::update_many()
        .set(ActiveModel {
            prerequisite_quest_id: Set(None),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::PrerequisiteQuestId.eq(id))
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    Ok(())
}

/// The servers of a network share their quests: each of them may change them. The
/// bot only let the main one.
async fn check_owner(db: &ADb, data_id: &str, id: &str) -> Result<(), Failure> {
    let owner = read_column::<Entity, String>(db, Column::GuildId, (Column::Id, id)).await?;
    match owner {
        Some(owner) if owner == data_id => Ok(()),
        Some(_) => Err(refused(StatusCode::FORBIDDEN, "api.quest_elsewhere")),
        None => Err(unknown()),
    }
}

/// The quest to finish before must exist, and not wait for this one: neither
/// would ever open.
async fn check_prerequisite(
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
async fn check_team(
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

fn unknown() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.quest_not_found")
}

fn name_taken(name: &str) -> Failure {
    Failure::refused(StatusCode::CONFLICT, &tf("api.quest_name_taken", &[name]))
}

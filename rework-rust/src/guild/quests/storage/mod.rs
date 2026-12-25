//! The quests in the database.
mod checks;

use runique::prelude::Serialize;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
    utils::aliases::ADb,
};
use sea_orm::{ActiveValue::Unchanged, Condition, Iterable, SqlErr, TransactionTrait};

use super::{definition::Definition, refused};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use checks::{MOST_GIVEAWAYS, check_owner, check_prerequisite, check_team};
use entities_community_life::giveaway;
use entities_games::{
    rpg_item,
    rpg_quest::{ActiveModel, Column, Entity, Model, RpgQuestObjective},
    rpg_quest_progress as progress,
};
use guild_core::network::data_server;

#[derive(Serialize)]
pub struct ListedItem {
    pub id: String,
    pub name: String,
    pub emoji: String,
}

#[derive(Serialize)]
pub struct ListedGiveaway {
    pub id: String,
    pub prize: String,
}

/// The server's quests, and what the form of a quest offers.
pub async fn all_quests(db: &ADb, guild_id: &str) -> Result<Value, DbErr> {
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
    let definitions: Vec<_> = quests
        .iter()
        .map(|quest| {
            let mut shown = quest_as_json(quest);
            shown["participants"] = participants.get(&quest.id).copied().unwrap_or(0).into();
            shown
        })
        .collect();
    let giveaways: Vec<_> = giveaways
        .into_iter()
        .map(|(id, prize)| ListedGiveaway { id, prize })
        .collect();
    let items: Vec<_> = items
        .into_iter()
        .map(|(id, name, emoji)| ListedItem { id, name, emoji })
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
pub fn quest_as_json(quest: &Model) -> Value {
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

fn unknown() -> Failure {
    refused(StatusCode::NOT_FOUND, "api.quest_not_found")
}

fn name_taken(name: &str) -> Failure {
    Failure::refused(StatusCode::CONFLICT, &tf("api.quest_name_taken", &[name]))
}

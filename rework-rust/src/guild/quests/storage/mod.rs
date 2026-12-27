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
use sea_query::Func;

use super::{definition::Definition, refused};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::iso_date;
use checks::{MOST_GIVEAWAYS, check_owner, check_prerequisite, check_team};
use entities_community_life::giveaway;
use entities_games::{
    rpg_item,
    rpg_quest::{ActiveModel, Column, Entity, Model, RpgQuestObjective, RpgQuestScope},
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
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct QuestsAnswer {
    pub definitions: Vec<ListedQuest>,
    pub total_claimed: i64,
    pub objectives: Vec<RpgQuestObjective>,
    pub giveaways: Vec<ListedGiveaway>,
    pub items: Vec<ListedItem>,
}

#[derive(Serialize)]
pub struct ListedQuest {
    #[serde(flatten)]
    pub quest: ShownQuest,
    pub participants: i64,
}

pub async fn all_quests(db: &ADb, guild_id: &str) -> Result<QuestsAnswer, DbErr> {
    let guild_id = data_server(db, guild_id).await;
    let guild_id = guild_id.as_str();
    let quests = Entity::find()
        .filter(Column::GuildId.eq(guild_id))
        .order_by_asc(Column::Scope)
        .order_by_asc(Column::Name)
        .all(db);
    // A team's quest is paid once for the team: only the others count as claimed.
    let alone = Condition::all().add(progress::Column::TeamKey.eq(""));
    let claimed = Func::sum(Expr::col(progress::Column::Completions)).filter(alone);
    let followed = progress::Entity::find()
        .select_only()
        .column(progress::Column::QuestId)
        .column_as(progress::Column::Id.count(), "participants")
        .expr_as(claimed, "claimed")
        .filter(progress::Column::GuildId.eq(guild_id))
        .group_by(progress::Column::QuestId)
        .into_tuple::<(String, i64, Option<i64>)>()
        .all(db);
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
    let (quests, followed, giveaways, items) =
        tokio::try_join!(quests, followed, giveaways, items)?;

    let claimed: i64 = followed.iter().filter_map(|(.., claimed)| *claimed).sum();
    let participants: HashMap<String, i64> = followed
        .into_iter()
        .map(|(quest_id, participants, _)| (quest_id, participants))
        .collect();
    let definitions = quests
        .into_iter()
        .map(|quest| ListedQuest {
            participants: participants.get(&quest.id).copied().unwrap_or(0),
            quest: quest_as_json(quest),
        })
        .collect();
    let giveaways = giveaways
        .into_iter()
        .map(|(id, prize)| ListedGiveaway { id, prize })
        .collect();
    let items = items
        .into_iter()
        .map(|(id, name, emoji)| ListedItem { id, name, emoji })
        .collect();
    Ok(QuestsAnswer {
        definitions,
        total_claimed: claimed,
        objectives: RpgQuestObjective::iter().collect(),
        giveaways,
        items,
    })
}

/// A quest as the dashboard reads it.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownQuest {
    pub id: String,
    pub guild_id: String,
    pub name: String,
    pub description: String,
    pub emoji: String,
    pub objective: RpgQuestObjective,
    pub target: i32,
    pub scope: RpgQuestScope,
    pub team_mode: String,
    pub repeatable: bool,
    pub window_hours: i32,
    pub reward_coins: i32,
    pub reward_xp: i32,
    pub reward_clan_points: i32,
    pub enabled: bool,
    pub conditions: Option<Value>,
    pub rewards: Option<Value>,
    pub prerequisite_quest_id: Option<String>,
    pub active_from: Option<String>,
    pub active_until: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

pub fn quest_as_json(quest: Model) -> ShownQuest {
    ShownQuest {
        id: quest.id,
        guild_id: quest.guild_id,
        name: quest.name,
        description: quest.description,
        emoji: quest.emoji,
        objective: quest.objective,
        target: quest.target,
        scope: quest.scope,
        team_mode: quest.team_mode,
        repeatable: quest.repeatable,
        window_hours: quest.window_hours,
        reward_coins: quest.reward_coins,
        reward_xp: quest.reward_xp,
        reward_clan_points: quest.reward_clan_points,
        enabled: quest.enabled,
        conditions: quest.conditions,
        rewards: quest.rewards,
        prerequisite_quest_id: quest.prerequisite_quest_id,
        active_from: quest.active_from.as_ref().map(iso_date),
        active_until: quest.active_until.as_ref().map(iso_date),
        created_at: iso_date(&quest.created_at),
        updated_at: iso_date(&quest.updated_at),
    }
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
    let owner = async {
        match id {
            Some(id) => check_owner(db, &data_id, id).await,
            None => Ok(()),
        }
    };
    let (twin, prerequisite, team, owner) = tokio::join!(
        twin.into_tuple::<String>().one(db),
        check_prerequisite(db, &data_id, &quest, id),
        check_team(db, guild_id, &data_id, &quest),
        owner,
    );
    if twin?.is_some() {
        return Err(name_taken(&name));
    }
    prerequisite?;
    if let (Some(Some(from)), Some(Some(until))) = (quest.active_from, quest.active_until)
        && until <= from
    {
        return Err(refused(StatusCode::BAD_REQUEST, "api.quest_dates_reversed"));
    }
    team.and(owner)?;
    let columns = quest.into_columns();
    let saved = if let Some(id) = id {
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

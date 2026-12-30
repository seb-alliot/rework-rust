//! `POST /economy/raid/bosses`, `DELETE /economy/raid/bosses/{boss_id}` and
//! `POST /economy/raid/seed`: the bosses a server fights as a whole.
//! `raids::raid_start` starts a raid.
mod next_raid;
mod shipped_bosses;

use runique::sea_orm::{ActiveValue::Unchanged, TransactionTrait};
use runique::{
    aliases::ADb,
    prelude::{serde_json::json, *},
    translation::tf,
};

use crate::{
    answer_of, enter,
    formulaires::{RaidBoss, adventure::raid_boss::spells_named},
    game_settings::settings,
    record_write, refused,
};
use base_database::{db::now, whole_row::whole_row};
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_games::rpg_raid_boss::{ActiveModel, Column, Entity};
use guild_core::{access::InGuild, network::data_server_of};
use next_raid::follow_in_settings;

pub(super) use next_raid::boss_to_come;
pub(crate) use next_raid::follow_in_next_raid;
pub(crate) use shipped_bosses::{SHIPPED, Shipped};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

#[derive(Deserialize)]
pub struct BossInPath {
    boss_id: String,
}

/// The name of the boss.
async fn find(db: &ADb, data_id: &str, boss_id: &str) -> Result<String, Failure> {
    let (owner, name) = Entity::find_by_id(boss_id)
        .select_only()
        .columns([Column::GuildId, Column::Name])
        .into_tuple::<(String, String)>()
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.raid_boss_not_found"))?;
    if owner != data_id {
        return Err(refused(StatusCode::FORBIDDEN, "api.raid_boss_elsewhere"));
    }
    Ok(name)
}

/// `POST /economy/raid/bosses`: adds a boss, or writes the one whose `id` is
/// sent.
pub async fn save_boss(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let columns = RaidBoss::read(&body)?;
    let name = text(body.get("name"));
    let id = Some(text(body.get("id"))).filter(|id| !id.is_empty());
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let mut twin = search!(Entity => GuildId eq data_id.as_str(), Name eq name);
    if let Some(id) = id {
        twin = twin.filter(Column::Id.ne(id));
    }
    let before = async {
        match id {
            Some(id) => find(db, &data_id, id).await.map(Some),
            None => Ok(None),
        }
    };
    let (twins, before) = tokio::join!(twin.count(db), before);
    if twins? > 0 {
        let why = tf("api.raid_boss_name_taken", &[name]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let (boss, action) = if let Some((id, before)) = id.zip(before?) {
        let row = ActiveModel {
            id: Unchanged(id.to_string()),
            ..columns
        };
        let transaction = db.begin().await?;
        let boss = row.update(&transaction).await?;
        if boss.name != before {
            follow_in_settings(&transaction, &data_id, &before, Some(&boss.name)).await?;
        }
        transaction.commit().await?;
        (boss, "Modification boss de raid")
    } else {
        let row = ActiveModel {
            guild_id: Set(data_id.clone()),
            ..columns
        };
        (row.insert(db).await?, "Création boss de raid")
    };
    follow_in_next_raid(db, &settings::of_server(db, &data_id).await?).await;

    let details = format!("{} (niv. {})", boss.name, boss.level);
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(answer_of("boss", whole_row(&boss)))
}

/// `DELETE /economy/raid/bosses/{boss_id}`. The past raids keep what they
/// copied of it.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(BossInPath { boss_id }): Path<BossInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let boss = find(db, &data_id, &boss_id).await?;
    let transaction = db.begin().await?;
    Entity::delete_by_id(boss_id).exec(&transaction).await?;
    follow_in_settings(&transaction, &data_id, &boss, None).await?;
    transaction.commit().await?;
    follow_in_next_raid(db, &settings::of_server(db, &data_id).await?).await;

    let action = "Suppression boss de raid";
    record_write(&engine, &member, "Manuel", action, &boss).await;
    Ok(answer_of("success", true))
}

/// Writes the shipped bosses the server doesn't have, and counts them.
pub(super) async fn write_missing(db: &ADb, data_id: &str) -> Result<usize, DbErr> {
    let known: Vec<String> = search!(Entity => GuildId eq data_id)
        .into_select()
        .select_only()
        .column(Column::Name)
        .into_tuple()
        .all(db)
        .await?;
    let missing: Vec<ActiveModel> = SHIPPED
        .iter()
        .filter(|shipped| !known.iter().any(|name| name == shipped.name))
        .map(|shipped| ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(data_id.to_string()),
            name: Set(shipped.name.to_string()),
            description: Set(shipped.description.to_string()),
            emoji: Set(shipped.emoji.to_string()),
            level: Set(shipped.level),
            attack: Set(shipped.attack),
            defense: Set(shipped.defense),
            speed: Set(shipped.speed),
            spells: Set(json!(spells_named(shipped.spells))),
            artwork: Set(None),
            enabled: Set(true),
            created_at: Set(now()),
            updated_at: Set(now()),
        })
        .collect();
    let written = missing.len();
    if written > 0 {
        Entity::insert_many(missing)
            .on_conflict_do_nothing_on([Column::GuildId, Column::Name])
            .exec_without_returning(db)
            .await?;
    }
    Ok(written)
}

/// `POST /economy/raid/seed`: brings back the shipped bosses the server no
/// longer has.
pub async fn restore(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let restored = write_missing(db, &data_id).await?;

    let details = format!("{restored} boss livré(s) de base rétabli(s)");
    let action = "Restauration des boss de raid";
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "success": true, "restored": restored })).into_response())
}

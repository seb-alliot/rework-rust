//! `POST /economy/monsters`, `PATCH` and `DELETE
//! /economy/monsters/{monster_id}`: what a server changes in its bestiary.
//!
//! Nobody writes a shipped monster: changing one, or switching it off, writes
//! a copy of the server's own under the same name.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::{ActiveValue::Unchanged, Condition, IntoActiveModel, TransactionTrait},
    translation::tf,
};
use sea_query::{Func, OnConflict};

use crate::{
    enter,
    formulaires::{Monster, drops_in},
    record_write,
    rewards::reward_checks::{check_items, check_role, check_titles},
};
use base_database::{db::create_or_change, whole_row::whole_row};
use base_web::{
    request::JsonBody,
    response::{Failure, answer_of},
};
use base_writing::sent_values::text;
use entities_games::{
    rpg_dungeon as dungeon,
    rpg_monster::{ActiveModel, Column, Entity, Model},
};
use guild_core::{access::InGuild, network::data_server_of};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;

#[derive(Deserialize)]
pub struct MonsterInPath {
    monster_id: String,
}

/// The monster, shipped or of the server.
async fn find(db: &ADb, data_id: &str, monster_id: &str) -> Result<Model, Failure> {
    let monster = search!(Entity => Id eq monster_id)
        .first(db)
        .await?
        .ok_or_else(|| Failure::unknown("api.monster_not_found"))?;
    if monster.guild_id.as_deref().is_some_and(|id| id != data_id) {
        return Err(Failure::because(
            StatusCode::FORBIDDEN,
            "api.monster_elsewhere",
        ));
    }
    Ok(monster)
}

/// Whether a shipped monster has this name.
async fn is_shipped(db: &ADb, name: &str) -> Result<bool, DbErr> {
    let shipped = search!(Entity => GuildId isnull, Name eq name)
        .count(db)
        .await?;
    Ok(shipped > 0)
}

/// Refuses the name of a shipped monster, and one the server already uses.
async fn check_free(
    db: &ADb,
    data_id: &str,
    name: &str,
    except: Option<&str>,
) -> Result<(), Failure> {
    let mut twin = search!(Entity => Name eq name).filter(
        Condition::any()
            .add(Column::GuildId.is_null())
            .add(Column::GuildId.eq(data_id)),
    );
    if let Some(except) = except {
        twin = twin.filter(Column::Id.ne(except));
    }
    let twin = twin
        .into_select()
        .select_only()
        .column(Column::GuildId)
        .into_tuple::<Option<String>>()
        .one(db)
        .await?;
    let why = match twin {
        None => return Ok(()),
        Some(None) => "api.monster_shipped_name",
        Some(Some(_)) => "api.monster_name_taken",
    };
    Err(Failure::refused(StatusCode::CONFLICT, &tf(why, &[name])))
}

fn monster_as_json(monster: &Model) -> Value {
    let mut line = whole_row(monster);
    line["drops"] = json!(drops_in(&monster.drops));
    line
}

fn named(monster: &Model) -> String {
    let kind = if monster.is_boss { "Boss" } else { "Monstre" };
    format!("{kind} : {}", monster.name)
}

/// Writes the changed monster of the server. The floors of the dungeons name
/// their boss: they follow its new name.
async fn change(db: &ADb, before: Model, columns: ActiveModel) -> Result<Model, DbErr> {
    let transaction = db.begin().await?;
    let row = ActiveModel {
        id: Unchanged(before.id),
        ..columns
    };
    let monster = row.update(&transaction).await?;
    if monster.name != before.name {
        let renamed = Func::cust("array_replace").args([
            Expr::col(dungeon::Column::BossNames),
            Expr::val(before.name),
            Expr::val(monster.name.clone()),
        ]);
        dungeon::Entity::update_many()
            .col_expr(dungeon::Column::BossNames, Expr::expr(renamed))
            .filter(dungeon::Column::GuildId.eq(before.guild_id))
            .exec(&transaction)
            .await?;
    }
    transaction.commit().await?;
    Ok(monster)
}

/// `POST /economy/monsters`: adds a monster, or writes the one whose `id` is
/// sent.
pub async fn save_monster(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(Failure::because(WRONG, "api.body_missing"));
    }
    let form = Monster::read(&body).map_err(|why| Failure::refused(WRONG, &why))?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let id = Some(text(body.get("id"))).filter(|id| !id.is_empty());
    let before = match id {
        Some(id) => Some(find(db, &data_id, id).await?),
        None => None,
    };

    // Only a new role is checked: a monster whose role can no longer be given
    // has to stay changeable.
    let old_role = before
        .as_ref()
        .and_then(|one| one.first_kill_role_id.as_ref());
    let new_role = form.first_role.as_ref().filter(|id| Some(*id) != old_role);
    let role = async {
        match new_role {
            Some(role_id) => check_role(db, &member, role_id).await,
            None => Ok(()),
        }
    };
    let items = form.items();
    let titles: Vec<&str> = [&form.first_title, &form.win_title]
        .into_iter()
        .filter_map(|title| title.as_deref())
        .collect();
    let (role, items, titles) = tokio::join!(
        role,
        check_items(db, &member, &data_id, &items),
        check_titles(db, &data_id, &titles),
    );
    role.and(items).and(titles)?;
    let (monster, action, hides_shipped) = match before {
        None => {
            check_free(db, &data_id, &form.name, None).await?;
            let monster = form.into_columns(&data_id).insert(db).await?;
            (monster, "Création monstre RPG", false)
        }
        Some(before) => {
            let has_original = before.guild_id.is_none() || is_shipped(db, &before.name).await?;
            if form.name != before.name {
                if has_original {
                    return Err(Failure::because(WRONG, "api.monster_shipped_rename"));
                }
                check_free(db, &data_id, &form.name, Some(&before.id)).await?;
            }
            let columns = form.into_columns(&data_id);
            let monster = if before.guild_id.is_none() {
                create_or_change(db, columns, &[Column::GuildId, Column::Name]).await?
            } else {
                change(db, before, columns).await?
            };
            (monster, "Modification monstre RPG", has_original)
        }
    };

    let mut details = format!("{} (niv. {})", named(&monster), monster.level);
    if hides_shipped {
        details += " - copie propre au serveur du monstre livré de base";
    }
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(answer_of("monster", monster_as_json(&monster)))
}

/// `PATCH /economy/monsters/{monster_id}`: `{ enabled }`.
pub async fn switch(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MonsterInPath { monster_id }): Path<MonsterInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let Some(is_on) = body.get("enabled").and_then(Value::as_bool) else {
        return Err(Failure::because(WRONG, "api.game_switch_missing"));
    };
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let monster = find(db, &data_id, &monster_id).await?;
    let monster = if monster.guild_id.is_some() {
        let row = ActiveModel {
            id: Unchanged(monster.id),
            enabled: Set(is_on),
            ..Default::default()
        };
        row.update(db).await?
    } else {
        // A copy already there keeps what the server wrote on it.
        let read_again = json!(drops_in(&monster.drops));
        let copy = ActiveModel {
            id: Set(Uuid::now_v7().to_string()),
            guild_id: Set(Some(data_id)),
            drops: Set(read_again),
            enabled: Set(is_on),
            ..monster.into_active_model()
        };
        Entity::insert(copy)
            .on_conflict(
                OnConflict::columns([Column::GuildId, Column::Name])
                    .update_column(Column::Enabled)
                    .to_owned(),
            )
            .exec_with_returning(db)
            .await?
    };

    let action = if is_on {
        "Réactivation monstre RPG"
    } else {
        "Désactivation monstre RPG"
    };
    record_write(&engine, &member, "Manuel", action, &named(&monster)).await;
    Ok(answer_of("monster", monster_as_json(&monster)))
}

/// `DELETE /economy/monsters/{monster_id}`: a monster of the server. Removing
/// a copy brings the original back.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MonsterInPath { monster_id }): Path<MonsterInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let monster = find(db, &data_id, &monster_id).await?;
    if monster.guild_id.is_none() {
        let why = "api.monster_shipped_removal";
        return Err(Failure::because(StatusCode::FORBIDDEN, why));
    }
    let brings_back = is_shipped(db, &monster.name).await?;
    Entity::delete_by_id(monster_id.as_str()).exec(db).await?;

    let action = if brings_back {
        "Restauration monstre RPG par défaut"
    } else {
        "Suppression monstre RPG"
    };
    record_write(&engine, &member, "Manuel", action, &named(&monster)).await;
    Ok(Json(json!({ "success": true, "restoredGlobal": brings_back })).into_response())
}

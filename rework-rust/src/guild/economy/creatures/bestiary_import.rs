//! `POST /economy/monsters/import`: the monsters of a file, written by
//! `bestiary_export`. A monster already there under the same name is
//! replaced, the others stay.
use runique::prelude::serde_json::{Value, json};
use runique::{
    prelude::*,
    translation::{t, tf},
};
use sea_orm::TransactionTrait;

use super::bestiary::Bestiary;
use crate::{
    enter,
    formulaires::{Monster, SentMonster},
    record_write, refused,
    rewards::reward_checks::items_of,
};
use base::common::{
    database::db::create_or_change,
    web::{request::JsonBody, response::Failure},
};
use entities_games::{
    rpg_item as item,
    rpg_monster::{Column, Model},
};
use guild_core::{access::InGuild, network::data_server};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
const MOST_MONSTERS: usize = 500;

fn invalid(why: &str) -> Failure {
    Failure::refused(WRONG, why)
}

/// The monsters of the file, all read before any is written: half a bestiary
/// could only be put right by hand.
fn read(body: &Value) -> Result<Vec<SentMonster>, Failure> {
    let list = body.as_array();
    let list = list
        .or_else(|| body.get("monsters")?.as_array())
        .ok_or_else(|| refused(WRONG, "api.bestiary_file_invalid"))?;
    if list.is_empty() {
        return Err(refused(WRONG, "api.bestiary_file_empty"));
    }
    if list.len() > MOST_MONSTERS {
        return Err(invalid(&tf("api.bestiary_file_too_long", &[MOST_MONSTERS])));
    }
    let mut names: HashSet<String> = HashSet::with_capacity(list.len());
    let mut monsters = Vec::with_capacity(list.len());
    for (place, sent) in (1..).zip(list) {
        let at_place = |why: &str| {
            let place = i32::to_string(&place);
            invalid(&tf("api.bestiary_file_line", &[place.as_str(), why]))
        };
        if !sent.is_object() {
            return Err(at_place(&t("api.bestiary_file_not_monster")));
        }
        let monster = Monster::read(sent).map_err(|why| at_place(&why))?;
        if !names.insert(monster.name.clone()) {
            return Err(invalid(&tf("api.bestiary_file_twice", &[&monster.name])));
        }
        monsters.push(monster);
    }
    Ok(monsters)
}

/// `POST /economy/monsters/import`. Rewards naming an item the server doesn't
/// have are left out and counted. The file carries neither role nor title:
/// those already set stay.
pub async fn import_bestiary(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let monsters = read(&body)?;
    let data_id = data_server(db, &member.guild_id).await;
    let items = item::Entity::find()
        .select_only()
        .column(item::Column::Name)
        .filter(items_of(&data_id))
        .into_tuple::<String>()
        .all(db);
    let (items, bestiary) = tokio::try_join!(items, Bestiary::of_server(db, &data_id))?;
    let items: HashSet<String> = items.into_iter().collect();
    let known: HashMap<&str, &Model> = bestiary
        .shown()
        .map(|monster| (monster.name.as_str(), monster))
        .collect();

    let (mut created, mut updated, mut left_out) = (0, 0, 0);
    let transaction = db.begin().await?;
    for mut monster in monsters {
        let sent = monster.drops.len();
        monster.drops.retain(|drop| {
            let name = drop["itemName"].as_str();
            name.is_some_and(|name| items.contains(name))
        });
        left_out += sent - monster.drops.len();
        if monster
            .first_item
            .as_ref()
            .is_some_and(|name| !items.contains(name))
        {
            monster.first_item = None;
            left_out += 1;
        }
        let before = known.get(monster.name.as_str());
        monster.first_role = before.and_then(|before| before.first_kill_role_id.clone());
        monster.first_title = before.and_then(|before| before.first_kill_title_id.clone());
        monster.win_title = before.and_then(|before| before.win_title_id.clone());
        if before.is_some() {
            updated += 1;
        } else {
            created += 1;
        }
        let row = monster.into_columns(&data_id);
        create_or_change(&transaction, row, &[Column::GuildId, Column::Name]).await?;
    }
    transaction.commit().await?;

    let mut details = format!("{created} créature(s) ajoutée(s), {updated} remplacée(s)");
    if left_out > 0 {
        details += &format!(" - {left_out} butin(s) retiré(s), objet inconnu ici");
    }
    let action = "Import du bestiaire RPG";
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({
        "success": true,
        "created": created,
        "updated": updated,
        "droppedLoot": left_out,
    }))
    .into_response())
}

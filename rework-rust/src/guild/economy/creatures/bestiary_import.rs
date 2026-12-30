//! `POST /economy/monsters/import`: the monsters of a file, written by
//! `bestiary_export`. A monster already there under the same name is
//! replaced, the others stay.
use runique::prelude::serde_json::Value;
use runique::sea_orm::{DerivePartialModel, Iterable};
use runique::{
    prelude::*,
    translation::{t, tf},
};
use sea_query::OnConflict;

use super::known_monsters::{Bestiary, Listed};
use crate::{
    enter,
    formulaires::{Monster, SentMonster},
    record_write, refused,
    rewards::reward_checks::items_of,
};
use base_web::{request::JsonBody, response::Failure};
use entities_games::{
    rpg_item as item,
    rpg_monster::{ActiveModel, Column, Entity},
};
use guild_core::{access::InGuild, network::data_server_of};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
const MOST_MONSTERS: usize = 500;

fn invalid(why: &str) -> Failure {
    Failure::refused(WRONG, why)
}

/// What a monster already there keeps through an import: its role and its titles.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "Entity")]
struct Replaced {
    guild_id: Option<String>,
    name: String,
    first_kill_role_id: Option<String>,
    first_kill_title_id: Option<String>,
    win_title_id: Option<String>,
}

impl Listed for Replaced {
    fn server(&self) -> Option<&str> {
        self.guild_id.as_deref()
    }

    fn name(&self) -> &str {
        &self.name
    }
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

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ImportedBestiary {
    pub success: bool,
    pub created: i32,
    pub updated: i32,
    pub dropped_loot: usize,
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
    let data_id = data_server_of(db, &member.guild_id, Entity).await;
    let items = item::Entity::find()
        .select_only()
        .column(item::Column::Name)
        .filter(items_of(&data_id))
        .into_tuple::<String>()
        .all(db);
    let (items, bestiary) = tokio::try_join!(items, Bestiary::<Replaced>::of_server(db, &data_id))?;
    let items: HashSet<String> = items.into_iter().collect();
    let known: HashMap<&str, &Replaced> = bestiary
        .shown()
        .map(|monster| (monster.name.as_str(), monster))
        .collect();

    let (mut created, mut updated, mut left_out) = (0, 0, 0);
    let mut rows: Vec<ActiveModel> = Vec::with_capacity(monsters.len());
    for mut monster in monsters {
        let sent = monster.drops.len();
        monster.drops.retain(|drop| items.contains(&drop.item_name));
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
        rows.push(monster.into_columns(&data_id));
    }
    // Every line of the file sets the same columns. A monster already there keeps the
    // others, its identifier among them.
    let key = [Column::GuildId, Column::Name];
    let written: Vec<Column> = Column::iter()
        .filter(|column| !matches!(column, Column::GuildId | Column::Name))
        .filter(|column| rows.first().is_some_and(|row| row.get(*column).is_set()))
        .collect();
    for row in &mut rows {
        row.id = Set(Uuid::now_v7().to_string());
    }
    Entity::insert_many(rows)
        .on_conflict(OnConflict::columns(key).update_columns(written).to_owned())
        .exec_without_returning(db)
        .await?;
    let mut details = format!("{created} créature(s) ajoutée(s), {updated} remplacée(s)");
    if left_out > 0 {
        details += &format!(" - {left_out} butin(s) retiré(s), objet inconnu ici");
    }
    let action = "Import du bestiaire RPG";
    record_write(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(ImportedBestiary {
        success: true,
        created,
        updated,
        dropped_loot: left_out,
    })
    .into_response())
}

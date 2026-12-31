//! What the game comes with, the same for every server: items, monsters,
//! events of the journeys and recipes (`rpgSeedService.ts`). Only what the
//! database misses is written: what is already there stays as it is.
use std::sync::atomic::{AtomicBool, Ordering};

use runique::{
    prelude::{serde_json::Value, *},
    serde::de::DeserializeOwned,
    tokio::sync::Mutex,
};

use crate::creatures::shipped_monsters;
use entities_games::{rpg_adventure_event as event, rpg_item as item, rpg_recipe as recipe};

const ITEMS: &str = include_str!("items.json");
const EVENTS: &str = include_str!("adventure_events.json");
const RECIPES: &str = include_str!("recipes.json");

/// Once by start of the bot is enough.
static IS_WRITTEN: AtomicBool = AtomicBool::new(false);
/// One writing at a time: the database takes twins, since an empty server
/// makes two rows different.
static WRITING: Mutex<()> = Mutex::const_new(());

const fn first_tier() -> i32 {
    1
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShippedItem {
    name: String,
    description: String,
    emoji: String,
    #[serde(rename = "type")]
    kind: String,
    rarity: String,
    price: i32,
    purchasable: bool,
    #[serde(default)]
    level_required: i32,
    #[serde(default)]
    atk_bonus: i32,
    #[serde(default)]
    def_bonus: i32,
    #[serde(default)]
    spd_bonus: i32,
    #[serde(default)]
    hp_bonus: i32,
    #[serde(default)]
    hp_restore: i32,
    #[serde(default)]
    energy_restore: i32,
    enchant_id: Option<String>,
    #[serde(default = "first_tier")]
    enchant_tier: i32,
}

#[derive(Deserialize)]
struct ShippedEvent {
    title: String,
    description: String,
    emoji: String,
    choices: Value,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct ShippedRecipe {
    result_item_name: String,
    ingredients: Value,
    coin_cost: i32,
    level_required: i32,
}

fn read<T: DeserializeOwned>(list: &str) -> Result<Vec<T>, DbErr> {
    serde_json::from_str(list).map_err(|error| DbErr::Custom(error.to_string()))
}

fn new_id() -> String {
    Uuid::now_v7().to_string()
}

/// Writes what the database misses. To call before the first screen of the
/// game; free once done.
pub async fn write_missing(db: &ADb) -> Result<(), DbErr> {
    if IS_WRITTEN.load(Ordering::Acquire) {
        return Ok(());
    }
    let _alone = WRITING.lock().await;
    if IS_WRITTEN.load(Ordering::Acquire) {
        return Ok(());
    }
    write_items(db).await?;
    shipped_monsters::write(db).await?;
    write_events(db).await?;
    // Last: a recipe names the item it makes.
    write_recipes(db).await?;
    IS_WRITTEN.store(true, Ordering::Release);
    Ok(())
}

async fn write_items(db: &ADb) -> Result<(), DbErr> {
    let known: HashSet<String> = shipped_items(db)
        .await?
        .into_iter()
        .map(|(_, name)| name)
        .collect();
    let mut missing = read::<ShippedItem>(ITEMS)?;
    missing.retain(|item| !known.contains(&item.name));
    if missing.is_empty() {
        return Ok(());
    }
    let rows = missing.into_iter().map(|shipped| item::ActiveModel {
        id: Set(new_id()),
        guild_id: Set(None),
        name: Set(shipped.name),
        description: Set(shipped.description),
        emoji: Set(shipped.emoji),
        kind: Set(shipped.kind),
        rarity: Set(shipped.rarity),
        price: Set(shipped.price),
        purchasable: Set(shipped.purchasable),
        level_required: Set(shipped.level_required),
        atk_bonus: Set(shipped.atk_bonus),
        def_bonus: Set(shipped.def_bonus),
        spd_bonus: Set(shipped.spd_bonus),
        hp_bonus: Set(shipped.hp_bonus),
        hp_restore: Set(shipped.hp_restore),
        energy_restore: Set(shipped.energy_restore),
        enchant_id: Set(shipped.enchant_id),
        enchant_tier: Set(shipped.enchant_tier),
        ..Default::default()
    });
    let written = item::Entity::insert_many(rows)
        .exec_without_returning(db)
        .await?;
    tracing::info!(written, "objets livrés ajoutés au catalogue global");
    Ok(())
}

/// The identifier and the name of the shipped items already there.
async fn shipped_items(db: &ADb) -> Result<Vec<(String, String)>, DbErr> {
    item::Entity::find()
        .select_only()
        .column(item::Column::Id)
        .column(item::Column::Name)
        .filter(item::Column::GuildId.is_null())
        .into_tuple()
        .all(db)
        .await
}

async fn write_events(db: &ADb) -> Result<(), DbErr> {
    let known: Vec<String> = event::Entity::find()
        .select_only()
        .column(event::Column::Title)
        .filter(event::Column::GuildId.is_null())
        .into_tuple()
        .all(db)
        .await?;
    let mut missing = read::<ShippedEvent>(EVENTS)?;
    missing.retain(|event| !known.contains(&event.title));
    if missing.is_empty() {
        return Ok(());
    }
    let rows = missing.into_iter().map(|shipped| event::ActiveModel {
        id: Set(new_id()),
        guild_id: Set(None),
        title: Set(shipped.title),
        description: Set(shipped.description),
        emoji: Set(shipped.emoji),
        choices: Set(shipped.choices),
    });
    let written = event::Entity::insert_many(rows)
        .exec_without_returning(db)
        .await?;
    tracing::info!(written, "événements d'aventure livrés ajoutés");
    Ok(())
}

async fn write_recipes(db: &ADb) -> Result<(), DbErr> {
    let made_by_name: HashMap<String, String> = shipped_items(db)
        .await?
        .into_iter()
        .map(|(id, name)| (name, id))
        .collect();
    let known: HashSet<String> = recipe::Entity::find()
        .select_only()
        .column(recipe::Column::ResultItemId)
        .filter(recipe::Column::GuildId.is_null())
        .into_tuple::<String>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    let rows: Vec<recipe::ActiveModel> = read::<ShippedRecipe>(RECIPES)?
        .into_iter()
        .filter_map(|shipped| {
            let made = made_by_name.get(&shipped.result_item_name)?;
            (!known.contains(made)).then(|| recipe::ActiveModel {
                id: Set(new_id()),
                guild_id: Set(None),
                result_item_id: Set(made.clone()),
                ingredients: Set(shipped.ingredients),
                coin_cost: Set(shipped.coin_cost),
                level_required: Set(shipped.level_required),
            })
        })
        .collect();
    if rows.is_empty() {
        return Ok(());
    }
    let written = recipe::Entity::insert_many(rows)
        .exec_without_returning(db)
        .await?;
    tracing::info!(written, "recettes livrées ajoutées");
    Ok(())
}

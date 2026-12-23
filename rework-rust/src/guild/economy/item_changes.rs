//! `POST /economy/items` and `DELETE /economy/items/{item_id}`: the items a
//! server adds to its shop. The shipped ones are shared by every server:
//! nobody changes them here.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, Condition, TransactionTrait};

use super::{
    enter,
    item_references::{Change, follow_in_recipes, follow_in_rewards},
    items::shown,
    player_changes::SLOTS,
    refused, written,
};
use crate::{
    common::{
        db::now,
        request::JsonBody,
        response::Failure,
        sent_values::{clamped, number, text},
    },
    entities::{
        rpg_item::{ActiveModel, Column, Entity, Model},
        rpg_profile as player,
    },
    guild::{access::InGuild, network::data_server},
};

const WRONG: StatusCode = StatusCode::BAD_REQUEST;
const KINDS: [&str; 7] = [
    "WEAPON",
    "ARMOR",
    "ACCESSORY",
    "POTION",
    "MATERIAL",
    "SCROLL",
    "QUEST",
];
const WORN: [&str; 3] = ["WEAPON", "ARMOR", "ACCESSORY"];
const DRUNK: &str = "POTION";
const SCROLL: &str = "SCROLL";
const RARITIES: [&str; 5] = ["COMMON", "UNCOMMON", "RARE", "EPIC", "LEGENDARY"];
/// What a scroll may lay on an item, and the highest step of each.
// Shared: packages/contracts, `RPG_ENCHANTMENTS`.
const ENCHANTMENTS: [&str; 9] = [
    "flame",
    "keen",
    "sunder",
    "vampiric",
    "bulwark",
    "vitality",
    "thorns",
    "warding",
    "swiftness",
];
const HIGHEST_STEP: i32 = 3;
const USUAL_EMOJI: &str = "📦";

const STATISTIC: RangeInclusive<i32> = 0..=10_000;
const LEVEL: RangeInclusive<i32> = 0..=1_000;
const LEVEL_XP: RangeInclusive<i32> = 0..=1_000_000;
const CLAN_POINTS: RangeInclusive<i32> = 0..=100_000;
const RAID_ASSAULTS: RangeInclusive<i32> = 0..=20;

#[derive(Deserialize)]
pub struct ItemInPath {
    item_id: String,
}

fn invalid(why: &str) -> Failure {
    Failure::refused(WRONG, why)
}

/// Refuses `sent` when it isn't one of `known`; `why` shows both.
fn check_known(sent: &str, known: &[&str], why: &str) -> Result<(), Failure> {
    if known.contains(&sent) {
        return Ok(());
    }
    Err(invalid(&tf(why, &[sent, known.join(", ").as_str()])))
}

/// An item as it was sent, and its price.
fn read(body: &Value) -> Result<(ActiveModel, f64), Failure> {
    let field = |name: &str| body.get(name);
    let name = text(field("name"));
    let kind = field("type").and_then(Value::as_str).unwrap_or_default();
    let price = field("price").filter(|price| !price.is_null());
    if name.is_empty() || kind.is_empty() || price.is_none() {
        return Err(refused(WRONG, "api.item_fields_missing"));
    }
    check_known(kind, &KINDS, "api.item_kind_unknown")?;
    // Discord refuses a menu whose option has no description: the whole shop
    // would stop opening.
    let description = text(field("description"));
    if description.is_empty() {
        return Err(refused(WRONG, "api.item_description_missing"));
    }
    let rarity = field("rarity").map(|rarity| rarity.as_str().unwrap_or_default());
    if let Some(rarity) = rarity {
        check_known(rarity, &RARITIES, "api.item_rarity_unknown")?;
    }
    // A negative price would pay the buyer.
    let price = number(price)
        .filter(|price| *price >= 0.0)
        .ok_or_else(|| refused(WRONG, "api.item_price_invalid"))?;
    let enchantment = field("enchantId").and_then(Value::as_str);
    let enchantment = enchantment.filter(|id| !id.is_empty());
    if kind == SCROLL && enchantment.is_none() {
        return Err(refused(WRONG, "api.item_scroll_empty"));
    }
    if let Some(id) = enchantment {
        check_known(id, &ENCHANTMENTS, "api.item_enchantment_unknown")?;
    }

    // Only a potion is drunk, only a piece of equipment is worn: a value kept
    // on the wrong kind would never count.
    let when = |applies: bool, name: &str, limits: RangeInclusive<i32>| {
        if applies {
            clamped(field(name), limits, 0)
        } else {
            0
        }
    };
    let (is_worn, is_drunk) = (WORN.contains(&kind), kind == DRUNK);
    let level_xp = when(is_drunk, "levelXpReward", LEVEL_XP);
    let clan_points = when(is_drunk, "clanPointsReward", CLAN_POINTS);
    let raid_assaults = when(is_drunk, "raidAssaultBonus", RAID_ASSAULTS);
    // The black market sells cheaper: an item giving something in another
    // module stays out of it, unless the server says otherwise.
    let gives_elsewhere = level_xp > 0 || clan_points > 0 || raid_assaults > 0;
    let is_on = |name: &str| field(name).and_then(Value::as_bool);
    let emoji = Some(text(field("emoji"))).filter(|emoji| !emoji.is_empty());

    let mut row = ActiveModel {
        name: Set(name.to_string()),
        description: Set(description.to_string()),
        emoji: Set(emoji.unwrap_or(USUAL_EMOJI).to_string()),
        kind: Set(kind.to_string()),
        atk_bonus: Set(when(is_worn, "atkBonus", STATISTIC)),
        def_bonus: Set(when(is_worn, "defBonus", STATISTIC)),
        spd_bonus: Set(when(is_worn, "spdBonus", STATISTIC)),
        hp_bonus: Set(when(is_worn, "hpBonus", STATISTIC)),
        hp_restore: Set(when(is_drunk, "hpRestore", STATISTIC)),
        energy_restore: Set(when(is_drunk, "energyRestore", STATISTIC)),
        level_xp_reward: Set(level_xp),
        clan_points_reward: Set(clan_points),
        raid_assault_bonus: Set(raid_assaults),
        price: Set(price.trunc() as i32),
        purchasable: Set(is_on("purchasable").unwrap_or(true)),
        black_market_eligible: Set(is_on("blackMarketEligible").unwrap_or(!gives_elsewhere)),
        ..Default::default()
    };
    // Left out, these stay as they are.
    if let Some(rarity) = rarity {
        row.rarity = Set(rarity.to_string());
    }
    if let Some(level) = field("levelRequired") {
        row.level_required = Set(clamped(Some(level), LEVEL, 0));
    }
    if let Some(enchantment) = enchantment {
        row.enchant_id = Set(Some(enchantment.to_string()));
        row.enchant_tier = Set(clamped(field("enchantTier"), 1..=HIGHEST_STEP, 1));
    }
    if let Some(is_salvageable) = is_on("salvageable") {
        row.salvageable = Set(is_salvageable);
    }
    Ok((row, price))
}

/// Follows `change` wherever the item is named; how many monsters it touched.
/// The item is already written: what fails here is told, nothing more.
async fn follow(db: &ADb, data_id: &str, change: &Change<'_>) -> usize {
    let monsters = follow_in_rewards(db, data_id, change).await;
    let monsters = monsters.unwrap_or_else(|error| {
        tracing::error!(%error, "récompenses non mises à jour après le changement d'un objet");
        0
    });
    if let Err(error) = follow_in_recipes(db, data_id, change).await {
        tracing::error!(%error, "recettes non mises à jour après le changement d'un objet");
    }
    monsters
}

async fn find(db: &ADb, item_id: &str) -> Result<Model, Failure> {
    Entity::find_by_id(item_id)
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.item_not_found"))
}

/// `POST /economy/items`: adds an item, or writes the one whose `id` is sent.
pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    if body.is_null() {
        return Err(refused(WRONG, "api.body_missing"));
    }
    let (columns, price) = read(&body)?;
    let data_id = data_server(db, &member.guild_id).await;
    let id = Some(text(body.get("id"))).filter(|id| !id.is_empty());
    let before = match id {
        Some(id) => Some(find(db, id).await?),
        None => None,
    };
    let is_elsewhere = |item: &Model| item.guild_id.as_deref() != Some(data_id.as_str());
    if before.as_ref().is_some_and(is_elsewhere) {
        return Err(refused(StatusCode::FORBIDDEN, "api.item_not_yours"));
    }
    // The database takes a name once a server.
    let name = text(body.get("name"));
    let mut twin = Entity::find()
        .filter(Column::GuildId.eq(data_id.as_str()))
        .filter(Column::Name.eq(name));
    if let Some(id) = id {
        twin = twin.filter(Column::Id.ne(id));
    }
    if twin.count(db).await? > 0 {
        let why = tf("api.item_name_taken", &[name]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }

    let (item, action) = if let Some(before) = before {
        let row = ActiveModel {
            id: Unchanged(before.id),
            ..columns
        };
        let item = row.update(db).await?;
        if before.name != item.name {
            let change = Change {
                from: HashSet::from([before.name.as_str()]),
                to: Some(&item.name),
            };
            follow(db, &data_id, &change).await;
        }
        (item, "Modification objet boutique")
    } else {
        let row = ActiveModel {
            guild_id: Set(Some(data_id)),
            ..columns
        };
        (row.insert(db).await?, "Création objet boutique")
    };
    let details = format!("Objet: {} ({}) - Prix: {price}", item.name, item.kind);
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "item": shown(&item) })).into_response())
}

/// `DELETE /economy/items/{item_id}`: the players lose it, and nothing gives
/// it any more.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(ItemInPath { item_id }): Path<ItemInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;
    let item = find(db, &item_id).await?;
    if item.guild_id.as_deref() != Some(data_id.as_str()) {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.item_not_yours_to_remove",
        ));
    }

    let transaction = db.begin().await?;
    let wears_it = SLOTS.iter().fold(Condition::any(), |any, slot| {
        any.add(slot.eq(item_id.as_str()))
    });
    let wearers = player::Entity::find()
        .filter(wears_it)
        .count(&transaction)
        .await?;
    for slot in SLOTS {
        player::Entity::update_many()
            .col_expr(slot, Expr::value(None::<String>))
            .col_expr(player::Column::UpdatedAt, Expr::value(now()))
            .filter(slot.eq(item_id.as_str()))
            .exec(&transaction)
            .await?;
    }
    Entity::delete_by_id(item_id.as_str())
        .exec(&transaction)
        .await?;
    transaction.commit().await?;
    let change = Change {
        from: HashSet::from([item.name.as_str()]),
        to: None,
    };
    let monsters = follow(db, &data_id, &change).await;

    let mut details = format!("Objet {} supprimé.", item.name);
    if wearers > 0 {
        details += &format!(" Déséquipé de {wearers} profil(s).");
    }
    if monsters > 0 {
        details += &format!(" Retiré du butin de {monsters} créature(s).");
    }
    let action = "Suppression objet boutique";
    written(&engine, &member, "Manuel", action, &details).await;
    Ok(Json(json!({ "success": true })).into_response())
}

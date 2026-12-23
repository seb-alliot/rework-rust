//! What names an item by its name rather than by its identifier: the drops
//! and the first victories of the monsters, the chests of the dungeons, the
//! rewards of the fish book and of the tower, the recipes. Renaming or
//! removing the item has to follow there.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::ActiveValue::Unchanged;

use super::{bestiary_export::drops, recipes::ingredients};
use crate::{
    common::sent_values::text,
    entities::{
        rpg_dungeon as dungeon, rpg_fish_book_reward as book, rpg_monster as monster,
        rpg_recipe as recipe, rpg_tower_reward as tower,
    },
};

/// Items leaving the server, or one taking a new name.
pub(super) struct Change<'a> {
    pub from: HashSet<&'a str>,
    /// `None` for items that are gone.
    pub to: Option<&'a str>,
}

impl Change<'_> {
    fn touches(&self, line: &Value) -> bool {
        self.from.contains(text(line.get("itemName")))
    }

    fn names(&self) -> Vec<&str> {
        self.from.iter().copied().collect()
    }

    /// The new name of the lines, without those of an item that is gone.
    fn renamed(&self, lines: Vec<Value>) -> Vec<Value> {
        let kept = lines.into_iter().filter_map(|mut line| {
            if self.touches(&line) {
                line["itemName"] = json!(self.to?);
            }
            Some(line)
        });
        kept.collect()
    }

    /// The drops once changed. A name already there keeps its best chance.
    fn drops(&self, lines: Vec<Value>) -> Vec<Value> {
        let mut kept: Vec<Value> = Vec::with_capacity(lines.len());
        for line in self.renamed(lines) {
            let twin = kept
                .iter_mut()
                .find(|known| known["itemName"] == line["itemName"]);
            match twin {
                Some(known) if line["chance"].as_f64() > known["chance"].as_f64() => *known = line,
                Some(_) => {}
                None => kept.push(line),
            }
        }
        kept
    }

    /// The ingredients once changed. A name already there adds up.
    fn ingredients(&self, lines: Vec<Value>) -> Vec<Value> {
        let mut kept: Vec<(String, i64)> = Vec::with_capacity(lines.len());
        for line in self.renamed(lines) {
            let name = text(line.get("itemName"));
            let quantity = line["quantity"].as_i64().unwrap_or(1);
            match kept.iter_mut().find(|(known, _)| known == name) {
                Some((_, known)) => *known += quantity,
                None => kept.push((name.to_string(), quantity)),
            }
        }
        kept.into_iter()
            .map(|(name, quantity)| json!({ "itemName": name, "quantity": quantity }))
            .collect()
    }
}

/// Follows `change` in the rewards of the server; how many monsters it
/// touched.
pub(super) async fn follow_in_rewards(
    db: &impl ConnectionTrait,
    data_id: &str,
    change: &Change<'_>,
) -> Result<usize, DbErr> {
    let to = change.to.map(str::to_string);
    for column in [
        dungeon::Column::CompletionItemName,
        dungeon::Column::FirstClearItemName,
    ] {
        dungeon::Entity::update_many()
            .col_expr(column, Expr::value(to.clone()))
            .filter(dungeon::Column::GuildId.eq(data_id))
            .filter(column.is_in(change.names()))
            .exec(db)
            .await?;
    }
    book::Entity::update_many()
        .col_expr(book::Column::ItemName, Expr::value(to.clone()))
        .filter(book::Column::GuildId.eq(data_id))
        .filter(book::Column::ItemName.is_in(change.names()))
        .exec(db)
        .await?;
    // A reward of the tower whose item is gone leaves the shop by itself.
    if to.is_some() {
        tower::Entity::update_many()
            .col_expr(tower::Column::ItemName, Expr::value(to.clone()))
            .filter(tower::Column::GuildId.eq(data_id))
            .filter(tower::Column::ItemName.is_in(change.names()))
            .exec(db)
            .await?;
    }

    let monsters = monster::Entity::find()
        .select_only()
        .columns([
            monster::Column::Id,
            monster::Column::Drops,
            monster::Column::FirstKillItemName,
        ])
        .filter(monster::Column::GuildId.eq(data_id))
        .into_tuple::<(String, Value, Option<String>)>()
        .all(db)
        .await?;
    let mut touched = 0;
    for (id, stored, first) in monsters {
        let lines = drops(&stored);
        let is_dropped = lines.iter().any(|line| change.touches(line));
        let is_first = first.is_some_and(|name| change.from.contains(name.as_str()));
        if !is_dropped && !is_first {
            continue;
        }
        let mut row = monster::ActiveModel {
            id: Unchanged(id),
            ..Default::default()
        };
        if is_dropped {
            row.drops = Set(Value::Array(change.drops(lines)));
        }
        if is_first {
            row.first_kill_item_name = Set(to.clone());
        }
        row.update(db).await?;
        touched += 1;
    }
    Ok(touched)
}

/// Follows `change` in the recipes of the server. One left without any
/// ingredient goes: its item would be made out of nothing.
pub(super) async fn follow_in_recipes(
    db: &impl ConnectionTrait,
    data_id: &str,
    change: &Change<'_>,
) -> Result<(), DbErr> {
    let recipes = recipe::Entity::find()
        .select_only()
        .columns([recipe::Column::Id, recipe::Column::Ingredients])
        .filter(recipe::Column::GuildId.eq(data_id))
        .into_tuple::<(String, Value)>()
        .all(db)
        .await?;
    for (id, stored) in recipes {
        let lines = ingredients(&stored);
        if !lines.iter().any(|line| change.touches(line)) {
            continue;
        }
        let lines = change.ingredients(lines);
        if lines.is_empty() {
            recipe::Entity::delete_by_id(id).exec(db).await?;
            continue;
        }
        let row = recipe::ActiveModel {
            id: Unchanged(id),
            ingredients: Set(Value::Array(lines)),
            ..Default::default()
        };
        row.update(db).await?;
    }
    Ok(())
}

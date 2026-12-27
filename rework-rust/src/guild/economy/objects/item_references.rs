//! What names an item by its name rather than by its identifier: the drops
//! and the first victories of the monsters, the chests of the dungeons, the
//! rewards of the fish book and of the tower, the recipes. Renaming or
//! removing the item has to follow there.
use super::recipes::ingredients;
use crate::{
    formulaires::{DroppedItem, Ingredient, drops_in},
    many_rows::update_each,
};
use entities_games::{
    rpg_dungeon as dungeon, rpg_fish_book_reward as book, rpg_monster as monster,
    rpg_recipe as recipe, rpg_tower_reward as tower,
};
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;
use sea_orm::{ActiveValue::Unchanged, Condition};
use sea_query::CaseStatement;

/// Items leaving the server, or one taking a new name.
pub(crate) struct Change<'a> {
    pub from: HashSet<&'a str>,
    /// `None` for items that are gone.
    pub to: Option<&'a str>,
}

impl Change<'_> {
    fn touches(&self, name: &str) -> bool {
        self.from.contains(name)
    }

    fn names(&self) -> impl Iterator<Item = &str> {
        self.from.iter().copied()
    }

    /// What `name` becomes, `None` for an item that is gone.
    fn renamed(&self, name: String) -> Option<String> {
        if self.touches(&name) {
            self.to.map(str::to_string)
        } else {
            Some(name)
        }
    }

    /// The drops once changed. A name already there keeps its best chance.
    fn drops(&self, lines: Vec<DroppedItem>) -> Vec<DroppedItem> {
        let mut kept: Vec<DroppedItem> = Vec::with_capacity(lines.len());
        for line in lines {
            let Some(item_name) = self.renamed(line.item_name) else {
                continue;
            };
            let line = DroppedItem { item_name, ..line };
            match kept
                .iter_mut()
                .find(|known| known.item_name == line.item_name)
            {
                Some(known) if line.chance > known.chance => *known = line,
                Some(_) => {}
                None => kept.push(line),
            }
        }
        kept
    }

    /// The ingredients once changed. A name already there adds up.
    fn ingredients(&self, lines: Vec<Ingredient>) -> Vec<Ingredient> {
        let mut kept: Vec<Ingredient> = Vec::with_capacity(lines.len());
        for line in lines {
            let Some(item_name) = self.renamed(line.item_name) else {
                continue;
            };
            match kept.iter_mut().find(|known| known.item_name == item_name) {
                Some(known) => known.quantity += line.quantity,
                None => kept.push(Ingredient {
                    item_name,
                    quantity: line.quantity,
                }),
            }
        }
        kept
    }
}

/// Follows `change` in the rewards of the server; how many monsters it
/// touched.
pub(crate) async fn follow_in_rewards(
    db: &impl ConnectionTrait,
    data_id: &str,
    change: &Change<'_>,
) -> Result<usize, DbErr> {
    let to = change.to.map(str::to_string);
    let (completion, first_clear) = (
        dungeon::Column::CompletionItemName,
        dungeon::Column::FirstClearItemName,
    );
    let renamed = |column: dungeon::Column| {
        CaseStatement::new()
            .case(column.is_in(change.names()), Expr::value(to.clone()))
            .finally(Expr::col(column))
    };
    let names_it = Condition::any()
        .add(completion.is_in(change.names()))
        .add(first_clear.is_in(change.names()));
    dungeon::Entity::update_many()
        .col_expr(completion, renamed(completion).into())
        .col_expr(first_clear, renamed(first_clear).into())
        .filter(dungeon::Column::GuildId.eq(data_id))
        .filter(names_it)
        .exec(db)
        .await?;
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
    let mut touched = Vec::new();
    for (id, stored, first) in monsters {
        let lines = drops_in(&stored);
        let is_dropped = lines.iter().any(|line| change.touches(&line.item_name));
        let is_first = first.is_some_and(|name| change.touches(&name));
        if !is_dropped && !is_first {
            continue;
        }
        let mut row = monster::ActiveModel {
            id: Unchanged(id),
            ..Default::default()
        };
        if is_dropped {
            row.drops = Set(json!(change.drops(lines)));
        }
        if is_first {
            row.first_kill_item_name = Set(to.clone());
        }
        touched.push(row);
    }
    let columns = [monster::Column::Drops, monster::Column::FirstKillItemName];
    update_each(db, monster::Column::Id, &columns, &touched).await?;
    Ok(touched.len())
}

/// Follows `change` in the recipes of the server. One left without any
/// ingredient goes: its item would be made out of nothing.
pub(crate) async fn follow_in_recipes(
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
    let (mut changed, mut emptied) = (Vec::new(), Vec::new());
    for (id, stored) in recipes {
        let lines = ingredients(&stored);
        if !lines.iter().any(|line| change.touches(&line.item_name)) {
            continue;
        }
        let lines = change.ingredients(lines);
        if lines.is_empty() {
            emptied.push(id);
            continue;
        }
        changed.push(recipe::ActiveModel {
            id: Unchanged(id),
            ingredients: Set(json!(lines)),
            ..Default::default()
        });
    }
    if !emptied.is_empty() {
        recipe::Entity::delete_many()
            .filter(recipe::Column::Id.is_in(emptied))
            .exec(db)
            .await?;
    }
    let (id, ingredients) = (recipe::Column::Id, recipe::Column::Ingredients);
    update_each(db, id, &[ingredients], &changed).await?;
    Ok(())
}

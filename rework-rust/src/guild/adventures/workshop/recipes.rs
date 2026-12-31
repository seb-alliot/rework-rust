//! The recipes in use on a server.
use runique::prelude::*;
use runique::sea_orm::Condition;

use entities_games::{
    rpg_item::{Entity as Items, Model as Item},
    rpg_recipe::{Column, Entity, Model as Recipe},
};
use guild_progression::players::Playing;

pub trait Recipes: Playing {
    /// Each recipe with what it makes, by the level it asks. One written by the server
    /// replaces the shipped one that makes the same item.
    fn recipes(&self) -> impl Future<Output = Result<Vec<(Recipe, Item)>, DbErr>> + Send {
        async move {
            let of_server = Condition::any()
                .add(Column::GuildId.is_null())
                .add(Column::GuildId.eq(self.data_id()));
            let known = Entity::find()
                .find_also_related(Items)
                .filter(of_server)
                .order_by_asc(Column::LevelRequired)
                .all(self.db())
                .await?;
            let rewritten: HashSet<String> = known
                .iter()
                .filter(|(recipe, _)| recipe.guild_id.is_some())
                .map(|(recipe, _)| recipe.result_item_id.clone())
                .collect();
            let known = known.into_iter();
            Ok(known
                .filter(|(recipe, _)| {
                    recipe.guild_id.is_some() || !rewritten.contains(&recipe.result_item_id)
                })
                .filter_map(|(recipe, made)| Some((recipe, made?)))
                .collect())
        }
    }
}

impl<P: Playing> Recipes for P {}

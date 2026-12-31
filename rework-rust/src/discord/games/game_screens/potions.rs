//! The potions a player drinks without opening their bag, from the screens where one is
//! wanted and under a refusal for want of health or energy (`quickDrinkRow`,
//! `replyVitalsAlert` of `rpgPanelService.ts`).
use std::cmp::Reverse;

use runique::prelude::*;

use crate::{
    panels::{Panel, Route, Rpg},
    seat::Seat,
    texts::GameText,
};
use base_discord::requests::messages::{
    Embed, Message,
    components::Component,
    menus::{Asked, Choice, Menu},
};
use base_writing::format::name_sort_key;
use discord_shared::checks::failures::Failed;
use entities_games::{
    rpg_inventory_item as owned,
    rpg_item::{self as item, Model as Item},
    rpg_profile as player,
};
use guild_progression::players::Playing;

/// What `rpg:` calls the menu.
pub const DRINK: &str = "quickdrink";
const MOST_CHOICES: usize = 25;
const LONGEST_LABEL: usize = 100;

/// The screen the menu is on, which comes back once the potion is drunk.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Origin {
    Hub,
    /// A private refusal, which becomes the report.
    Alert,
    Travel,
    Dungeon,
}

/// What the potion must give back.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum Need {
    Any,
    Health,
    Energy,
}

impl Origin {
    const fn written(self) -> &'static str {
        match self {
            Self::Hub => "hub",
            Self::Alert => "alert",
            Self::Travel => "travel",
            Self::Dungeon => "dungeon",
        }
    }
}

impl Need {
    const fn written(self) -> &'static str {
        match self {
            Self::Any => "any",
            Self::Health => "hp",
            Self::Energy => "energy",
        }
    }

    const fn restored_by(self, potion: &Item) -> i32 {
        match self {
            Self::Any => potion.hp_restore.saturating_add(potion.energy_restore),
            Self::Health => potion.hp_restore,
            Self::Energy => potion.energy_restore,
        }
    }
}

/// Where a menu was and what it was for, as its name says.
pub fn asked_by(route: &Route<'_>) -> (Origin, Need) {
    let origin = match route.part(0) {
        Some("alert") => Origin::Alert,
        Some("travel") => Origin::Travel,
        Some("dungeon") => Origin::Dungeon,
        _ => Origin::Hub,
    };
    let need = match route.part(1) {
        Some("hp") => Need::Health,
        Some("energy") => Need::Energy,
        _ => Need::Any,
    };
    (origin, need)
}

pub trait QuickDrinks {
    /// The menu of the potions they own, `None` without any.
    fn potions_row(
        &self,
        origin: Origin,
        need: Need,
    ) -> impl Future<Output = Result<Option<Component>, DbErr>> + Send;

    /// Refuses for want of health or energy, with what to drink under it.
    fn refuse_for_want(
        &self,
        embed: Embed,
        need: Need,
    ) -> impl Future<Output = Result<(), Failed>> + Send;
}

impl QuickDrinks for Seat<'_> {
    async fn potions_row(&self, origin: Origin, need: Need) -> Result<Option<Component>, DbErr> {
        let (data_id, user_id) = (self.data_id(), self.user_id());
        let drinker = search!(player::Entity => GuildId eq data_id, UserId eq user_id)
            .into_select()
            .select_only()
            .columns([player::Column::Id, player::Column::FavoriteItemIds])
            .into_tuple::<(String, Option<Vec<String>>)>()
            .one(self.db())
            .await?;
        let Some((profile_id, favorites)) = drinker else {
            return Ok(None);
        };
        let favorites = favorites.unwrap_or_default();
        let mut potions: Vec<(i32, Item)> = owned::Entity::find()
            .find_also_related(item::Entity)
            .filter(owned::Column::RpgProfileId.eq(profile_id))
            .filter(owned::Column::Quantity.gt(0))
            .filter(item::Column::Kind.eq("POTION"))
            .all(self.db())
            .await?
            .into_iter()
            .filter_map(|(line, potion)| Some((line.quantity, potion?)))
            .filter(|(_, potion)| need == Need::Any || need.restored_by(potion) > 0)
            .collect();
        if potions.is_empty() {
            return Ok(None);
        }
        let is_favorite = |potion: &Item| favorites.contains(&potion.id);
        potions.sort_by_cached_key(|(_, potion)| {
            let restored = Reverse(need.restored_by(potion));
            (!is_favorite(potion), restored, name_sort_key(&potion.name))
        });
        let choices = potions.iter().take(MOST_CHOICES).map(|(quantity, potion)| {
            let star = if is_favorite(potion) { "⭐ " } else { "" };
            let label = format!("{star}{} ×{quantity}", potion.name);
            Choice {
                label: label.shortened(LONGEST_LABEL),
                value: potion.id.clone(),
                description: self.effects_of(potion).as_description(),
                emoji: potion.emoji.as_emoji(),
                is_chosen: false,
            }
        });
        let id = Rpg::id(self, DRINK, &[origin.written(), need.written()]);
        let asked = Asked::one(id, self.said("rpg_quickdrink_placeholder"));
        Ok(Some(Component::menu(Menu::of_choices(
            asked,
            choices.collect(),
        ))))
    }

    async fn refuse_for_want(&self, embed: Embed, need: Need) -> Result<(), Failed> {
        let potions = self.potions_row(Origin::Alert, need).await?;
        let message = Message::embed(embed).with_components(potions.into_iter().collect());
        self.call.answer_privately(&message).await
    }
}

impl Seat<'_> {
    fn effects_of(&self, potion: &Item) -> String {
        let effects = [
            ("rpg_quickdrink_hp", "hp", potion.hp_restore),
            ("rpg_quickdrink_energy", "energy", potion.energy_restore),
        ];
        let effects: Vec<String> = effects
            .into_iter()
            .filter(|(_, _, restored)| *restored > 0)
            .map(|(text, name, restored)| self.said_with(text, &[(name, &restored.to_string())]))
            .collect();
        effects.join(" · ")
    }
}

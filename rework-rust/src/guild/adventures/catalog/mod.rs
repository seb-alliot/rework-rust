//! Every item of a server, and where to get it (`rpgItemCatalogService.ts`). Nothing is
//! hidden: it is a guide, not a collection.
pub mod loots;

use runique::prelude::*;

use self::loots::{Looted, Loots};
use crate::{shops::Payers, workshop::recipes::Recipes};
use base_writing::name_order::place_of;
use entities_games::{
    rpg_item::{Entity as Items, Model as Item},
    rpg_monster::Model as Monster,
    rpg_monster_first_kill::{Column as FirstVictory, Entity as FirstVictories},
    rpg_recipe::Model as Recipe,
};
use guild_economy::{
    formulaires::Ingredient, objects::recipes::ingredients, rewards::reward_checks::items_of,
};
use guild_progression::{objectives::campaign::chapters::CHAPTERS, players::Playing};

/// The types, in the order they are listed in.
const KINDS: [&str; 6] = [
    "WEAPON",
    "ARMOR",
    "ACCESSORY",
    "POTION",
    "SCROLL",
    "MATERIAL",
];

/// An item, with the names of the creatures that give it.
pub struct Entry {
    pub item: Item,
    pub is_sold: bool,
    pub creatures: Vec<String>,
    pub bosses: Vec<String>,
    pub is_crafted: bool,
    /// Whose first victor will get it.
    pub first_victories: Vec<String>,
    /// Whose first victor got it: it can't be won any more, but it is no less unique.
    pub taken_victories: Vec<String>,
    pub is_in_campaign: bool,
}

impl Entry {
    const fn has_usual_source(&self) -> bool {
        self.is_sold || !self.creatures.is_empty() || !self.bosses.is_empty() || self.is_crafted
    }

    const fn is_won_once(&self) -> bool {
        !self.first_victories.is_empty() || !self.taken_victories.is_empty() || self.is_in_campaign
    }

    /// Won once and nowhere else.
    pub const fn is_unique(&self) -> bool {
        !self.has_usual_source() && self.is_won_once()
    }

    /// Nothing in the game gives it: only the staff does.
    pub const fn is_unavailable(&self) -> bool {
        !self.has_usual_source() && !self.is_won_once()
    }
}

/// Where an item comes from, to filter the catalog.
#[derive(Clone, Copy, Debug, Default, PartialEq, Eq)]
pub enum Source {
    #[default]
    All,
    Shop,
    Creature,
    Boss,
    Craft,
    Unique,
    Unavailable,
}

impl Source {
    pub const EACH: [Self; 7] = [
        Self::All,
        Self::Shop,
        Self::Creature,
        Self::Boss,
        Self::Craft,
        Self::Unique,
        Self::Unavailable,
    ];

    /// As the buttons name it.
    pub const fn key(self) -> &'static str {
        match self {
            Self::All => "all",
            Self::Shop => "shop",
            Self::Creature => "monster",
            Self::Boss => "boss",
            Self::Craft => "craft",
            Self::Unique => "unique",
            Self::Unavailable => "unavailable",
        }
    }

    pub const fn gives(self, entry: &Entry) -> bool {
        match self {
            Self::All => true,
            Self::Shop => entry.is_sold,
            Self::Creature => !entry.creatures.is_empty(),
            Self::Boss => !entry.bosses.is_empty(),
            Self::Craft => entry.is_crafted,
            Self::Unique => entry.is_unique(),
            Self::Unavailable => entry.is_unavailable(),
        }
    }
}

pub struct Catalog {
    /// By type, by level, then by name.
    pub entries: Vec<Entry>,
    loots: Vec<Looted>,
    recipes: Vec<(Recipe, Item)>,
}

/// What crafting an item takes.
pub struct Needs<'a> {
    pub recipe: &'a Recipe,
    /// Each with its emoji, when the server has such an item.
    pub materials: Vec<(Ingredient, Option<&'a str>)>,
}

/// All that is known of one item.
pub struct Sheet<'a> {
    pub entry: &'a Entry,
    /// The creatures that leave it, each with its chance: the likeliest first.
    pub drops: Vec<(&'a Monster, f64)>,
    pub recipe: Option<Needs<'a>>,
    /// What it helps to craft, and how many of it that takes.
    pub used_in: Vec<(&'a Item, i64)>,
}

impl Catalog {
    pub async fn of(player: &impl Playing) -> Result<Self, DbErr> {
        let (db, data_id) = (player.db(), player.data_id());
        let recipes = player.recipes().await?;
        let loots = player.loots().await?;
        let payers = Payers::of(player).await?;
        let beaten: Vec<String> = search!(FirstVictories => GuildId eq data_id)
            .into_select()
            .select_only()
            .column(FirstVictory::MonsterName)
            .into_tuple()
            .all(db)
            .await?;
        let beaten: HashSet<String> = beaten.into_iter().collect();

        // The item of the server hides the shipped one of the same name.
        let mut items: HashMap<String, Item> = HashMap::new();
        for item in Items::find().filter(items_of(data_id)).all(db).await? {
            if item.guild_id.is_some() || !items.contains_key(&item.name) {
                items.insert(item.name.clone(), item);
            }
        }
        let is_shop_open = player.settings().shop_enabled;
        let mut entries: Vec<Entry> = items
            .into_values()
            .map(|item| {
                let name = item.name.as_str();
                let left_by = |bosses: bool| {
                    let giving = loots.iter().filter(|loot| {
                        loot.creature.is_boss == bosses
                            && loot.drops.iter().any(|drop| drop.item_name == name)
                    });
                    giving.map(|loot| loot.creature.name.clone()).collect()
                };
                let promised_by = |taken: bool| {
                    let creatures = loots.iter().map(|loot| &loot.creature);
                    let promising = creatures.filter(|creature| {
                        creature.first_kill_item_name.as_deref() == Some(name)
                            && beaten.contains(&creature.name) == taken
                    });
                    promising.map(|creature| creature.name.clone()).collect()
                };
                Entry {
                    is_sold: is_shop_open && item.purchasable && payers.pay_for(&item),
                    creatures: left_by(false),
                    bosses: left_by(true),
                    is_crafted: recipes.iter().any(|(_, made)| made.name == name),
                    first_victories: promised_by(false),
                    taken_victories: promised_by(true),
                    is_in_campaign: is_in_campaign(name),
                    item,
                }
            })
            .collect();
        entries.sort_by_cached_key(|entry| {
            let item = &entry.item;
            let kind = KINDS.iter().position(|kind| *kind == item.kind);
            let kind = kind.unwrap_or(KINDS.len());
            (kind, item.level_required, place_of(&item.name))
        });
        Ok(Self {
            entries,
            loots,
            recipes,
        })
    }

    pub fn sheet(&self, item_id: &str) -> Option<Sheet<'_>> {
        let entry = self.entries.iter().find(|entry| entry.item.id == item_id)?;
        let name = entry.item.name.as_str();

        let mut drops: Vec<(&Monster, f64)> = Vec::new();
        for loot in &self.loots {
            let named = loot.drops.iter().filter(|drop| drop.item_name == name);
            drops.extend(named.map(|drop| (&loot.creature, drop.chance)));
        }
        drops.sort_by(|(one, its_chance), (other, chance)| {
            let likeliest = chance.total_cmp(its_chance);
            likeliest.then(one.level.cmp(&other.level))
        });

        let own = self.recipes.iter().find(|(_, made)| made.name == name);
        let recipe = own.map(|(recipe, _)| {
            let asked = ingredients(&recipe.ingredients).into_iter();
            let asked = asked.map(|asked| {
                let emoji = self.emoji_of(&asked.item_name);
                (asked, emoji)
            });
            Needs {
                recipe,
                materials: asked.collect(),
            }
        });
        let used_in = self.recipes.iter().filter_map(|(recipe, made)| {
            let asked = ingredients(&recipe.ingredients);
            let own = asked.iter().find(|asked| asked.item_name == name)?;
            Some((made, own.quantity))
        });
        Some(Sheet {
            entry,
            drops,
            recipe,
            used_in: used_in.collect(),
        })
    }

    fn emoji_of(&self, name: &str) -> Option<&str> {
        let entry = self.entries.iter().find(|entry| entry.item.name == name)?;
        Some(&entry.item.emoji)
    }
}

/// Whether a step or a chapter of the campaign gives it.
fn is_in_campaign(name: &str) -> bool {
    CHAPTERS.iter().any(|chapter| {
        let steps = chapter.steps.iter().map(|step| &step.reward);
        let mut rewards = steps.chain([&chapter.reward]);
        rewards.any(|reward| reward.item == Some(name))
    })
}

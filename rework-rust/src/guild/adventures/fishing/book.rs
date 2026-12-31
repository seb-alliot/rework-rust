//! The fish book: the species of the server, those the player caught, and the tiers they
//! finish.
use runique::prelude::*;
use runique::sea_orm::QueryTrait;

use super::Waters;
use entities_games::{
    rpg_fish::Model as OwnFish, rpg_fish_book_claim as claim, rpg_fish_book_reward as reward,
    rpg_fish_catch as fish_catch, rpg_title as title,
};
use guild_economy::fishing::fish::{BOOK, ShownBookReward, ShownFish, rewards, species};
use guild_progression::players::Playing;

/// The tier of the whole book.
pub const COMPLETE: &str = "COMPLETE";

/// How far the player is in a rarity, or in the whole book.
#[derive(Clone, Copy, Debug)]
pub struct Tier {
    pub name: &'static str,
    pub caught: usize,
    pub total: usize,
}

pub struct FishBook {
    own_fish: Vec<OwnFish>,
    /// By name, the species the server took out included.
    caught: HashMap<String, i64>,
    rewards: Vec<reward::Model>,
    /// The names of the titles among the rewards.
    titles: HashMap<String, String>,
    pub(super) claimed: HashSet<String>,
}

impl FishBook {
    pub async fn read(player: &impl Playing) -> Result<Self, DbErr> {
        let (db, data_id, user_id) = (player.db(), player.data_id(), player.user_id());
        let caught = search!(fish_catch::Entity => GuildId eq data_id, UserId eq user_id)
            .into_select()
            .select_only()
            .column(fish_catch::Column::FishName)
            .column_as(fish_catch::Column::Id.count(), "caught")
            .group_by(fish_catch::Column::FishName)
            .into_tuple::<(String, i64)>()
            .all(db);
        let title_ids = search!(reward::Entity => GuildId eq data_id, TitleId not_null)
            .into_select()
            .select_only()
            .column(reward::Column::TitleId)
            .into_query();
        let titles = title::Entity::find()
            .select_only()
            .columns([title::Column::Id, title::Column::Name])
            .filter(title::Column::Id.in_subquery(title_ids))
            .into_tuple::<(String, String)>()
            .all(db);
        let claimed = search!(claim::Entity => GuildId eq data_id, UserId eq user_id)
            .into_select()
            .select_only()
            .column(claim::Column::Tier)
            .into_tuple::<String>()
            .all(db);
        let rewards = search!(reward::Entity => GuildId eq data_id).all(db);
        let (own_fish, caught, rewards, titles, claimed) =
            tokio::try_join!(player.own_fish(), caught, rewards, titles, claimed)?;
        Ok(Self {
            own_fish,
            caught: caught.into_iter().collect(),
            rewards,
            titles: titles.into_iter().collect(),
            claimed: claimed.into_iter().collect(),
        })
    }

    /// The species that may still be caught, the most common first.
    pub fn species(&self) -> Vec<ShownFish<'_>> {
        let mut species = species(&self.own_fish, &self.caught);
        species.retain(|fish| fish.enabled);
        species
    }

    /// All the fish caught, those of a species taken out included.
    pub fn total_caught(&self) -> i64 {
        self.caught.values().sum()
    }

    /// What each tier gives.
    pub fn rewards(&self) -> Vec<ShownBookReward<'_>> {
        rewards(&self.rewards, &self.titles)
    }

    pub fn is_claimed(&self, tier: &str) -> bool {
        self.claimed.contains(tier)
    }

    /// The tiers of the book: a rarity without any species has none, or its reward would be
    /// won without fishing.
    pub fn tiers(&self) -> Vec<Tier> {
        let species = self.species();
        let tiers = BOOK.iter().map(|&(name, ..)| {
            let is_whole = name == COMPLETE;
            let mut tier = Tier {
                name,
                caught: 0,
                total: 0,
            };
            for fish in &species {
                if is_whole || fish.rarity == name {
                    tier.total += 1;
                    tier.caught += usize::from(fish.caught > 0);
                }
            }
            tier
        });
        tiers.filter(|tier| tier.total > 0).collect()
    }
}

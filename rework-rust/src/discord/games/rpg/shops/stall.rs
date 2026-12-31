//! What the shop and the sheet of its items read and write the same way.
use runique::prelude::DbErr;

use crate::bag_screens::item_texts::ItemTexts;
use discord_game_screens::Seat;
use entities_games::{rpg_item::Model as Item, rpg_profile::Model as Player};
use guild_adventures::shops::{discounted, for_sale, village_perks};
use guild_progression::players::Playing;

/// The shop, as one player finds it.
pub(super) struct Stall {
    pub(super) player: Player,
    pub(super) items: Vec<Item>,
    /// What their village takes off, from 0 to 1.
    pub(super) discount: f64,
}

pub(super) trait Stalls {
    fn stall(&self) -> impl Future<Output = Result<Stall, DbErr>> + Send;

    /// What an item does, on one line; empty when it does nothing by itself.
    fn effects_of(&self, item: &Item) -> String;

    /// What the player pays, beside the usual price when it is lower.
    fn price_of(&self, item: &Item, discount: f64) -> String;
}

impl Stalls for Seat<'_> {
    async fn stall(&self) -> Result<Stall, DbErr> {
        let player = self.player().await?;
        let items = for_sale(self).await?;
        let discount = village_perks(self, &player).await?.shop_discount;
        Ok(Stall {
            player,
            items,
            discount,
        })
    }

    fn effects_of(&self, item: &Item) -> String {
        let effects = [
            ("rpg_shop_stat_atk", item.atk_bonus),
            ("rpg_shop_stat_def", item.def_bonus),
            ("rpg_shop_stat_spd", item.spd_bonus),
            ("rpg_shop_stat_maxhp", item.hp_bonus),
            ("rpg_shop_stat_hp", item.hp_restore),
            ("rpg_shop_stat_energy", item.energy_restore),
            ("rpg_shop_stat_level_xp", item.level_xp_reward),
            ("rpg_shop_stat_clan_points", item.clan_points_reward),
            ("rpg_shop_stat_raid_assaults", item.raid_assault_bonus),
        ];
        let written: String = effects
            .into_iter()
            .filter(|(_, number)| *number != 0)
            .map(|(text, number)| self.said_number(text, "v", number))
            .collect();
        written.without_lead().trim_end().to_string()
    }

    fn price_of(&self, item: &Item, discount: f64) -> String {
        let (usual, price) = (item.price, discounted(item.price, discount));
        let emoji = &self.settings().currency_emoji;
        if price < usual {
            format!("~~{usual}~~ **{price}** {emoji}")
        } else {
            format!("**{price}** {emoji}")
        }
    }
}

pub(super) trait Led {
    /// Without the ` · ` that ties a text to the one before it.
    fn without_lead(&self) -> &str;
}

impl Led for str {
    fn without_lead(&self) -> &str {
        self.trim_start_matches(|lead: char| lead.is_whitespace() || lead == '·')
    }
}

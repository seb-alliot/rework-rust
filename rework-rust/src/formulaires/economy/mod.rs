//! The economy of a server and its RPG: `/dashboard/{guild_id}/economy` and
//! `/dashboard/{guild_id}/rpg`. `Reset` and `GuildDissolution` are written by
//! hand: they remove rows and write no column.
mod adventure_event;
mod clan_tower_settings;
mod dungeon;
mod dungeon_switch;
mod fish;
mod fish_book_reward;
mod fish_switch;
mod game_quest;
mod game_settings;
mod given_item;
mod guild_dissolution;
mod item;
mod monster;
mod monster_switch;
mod player_guild;
mod player_statistics;
mod promo_code;
mod raid_boss;
mod recipe;
mod reset;
pub mod role_playing;
mod server_economy;
mod shop_offer;
mod shop_settings;
mod title;
mod tower_reward;
mod tower_settings;

use runique::prelude::*;

pub use adventure_event::AdventureEvent;
pub use clan_tower_settings::ClanTowerSettings;
pub use dungeon::Dungeon;
pub use dungeon_switch::DungeonSwitch;
pub use fish::Fish;
pub use fish_book_reward::FishBookReward;
pub use fish_switch::FishSwitch;
pub use game_quest::GameQuest;
pub use game_settings::GameSettings;
pub use given_item::GivenItem;
pub use guild_dissolution::GuildDissolution;
pub use item::Item;
pub use monster::Monster;
pub use monster_switch::MonsterSwitch;
pub use player_guild::PlayerGuild;
pub use player_statistics::PlayerStatistics;
pub use promo_code::PromoCode;
pub use raid_boss::RaidBoss;
pub use recipe::Recipe;
pub use reset::Reset;
pub use server_economy::{
    BlackMarketRules, CodeDetails, CurrencyRules, DifficultyPick, FreshStart, ItemDetails,
    ItemGift, OfferDetails, OfferOrder, OrderRefusal, PacePick, PlayerFigures, ShopRules,
};
pub use shop_offer::ShopOffer;
pub use shop_settings::ShopSettings;
pub use title::Title;
pub use tower_reward::TowerReward;
pub use tower_settings::TowerSettings;

/// A whole number the routes bring back within its limits: its column, its
/// least, its most, and what it is when the body doesn't name it.
pub(super) type Number = (&'static str, i32, i32, i32);

/// For `customize`: what `numbers` are until something is sent.
pub(super) fn start_numbers(form: &mut Forms, numbers: &[Number]) {
    for (name, .., usual) in numbers {
        if let Some(field) = form.field_mut(name) {
            field.set_required(false, None);
            field.set_value(&usual.to_string());
        }
    }
}

/// For `clean_field`: brings the field `name` back within its limits, if it is
/// one of `numbers`. As in JavaScript, an empty text is 0.
pub(super) fn bring_back(form: &mut impl RuniqueForm, name: &str, numbers: &[Number]) {
    if let Some((_, least, most, _)) = numbers.iter().find(|(number, ..)| *number == name) {
        let number = form.cleaned::<i32>(name).unwrap_or(0).clamp(*least, *most);
        form.add_value(name, &number.to_string());
    }
}

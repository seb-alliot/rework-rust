//! The economy of a server and its RPG: `/dashboard/{guild_id}/economy` and
//! `/dashboard/{guild_id}/rpg`. Each form is drawn from the model it fills, and its `read`
//! holds the rules of what is sent, from the page or in JSON: the routes of `guild::economy`
//! call it once the rights are checked, then write.

pub mod adventure;
pub mod general;
mod objects;
mod people;
mod store;
pub mod towers;

use runique::{prelude::*, translation::t};

use base_web::response::Failure;

pub use adventure::adventure_event::{
    AdventureEvent, CHOICES, LONGEST_CHOICE, LONGEST_EVENT, LONGEST_EVENT_TITLE, MOST_CHOICES,
};
pub use adventure::dungeon::{Dungeon, FLOORS, MOST_FLOORS};
pub use adventure::game_quest::GameQuest;
pub use adventure::monster::{DroppedItem, LOOT, MOST_LOOT, Monster, SentMonster, drops_in};
pub use adventure::raid_boss::RaidBoss;
pub use general::game_settings::{GameSettings, SentSettings, TEAM_MODES, WrongSettings};
pub use general::market_rules::{self, MarketRules, SentRules};
pub use general::reset::Reset;
pub use general::server_economy::{DifficultyPick, OfferOrder, OrderRefusal, PacePick};
pub use objects::fish::Fish;
pub use objects::fish_book_reward::FishBookReward;
pub use objects::given_item::GivenItem;
pub use objects::item::Item;
pub use objects::recipe::{Ingredient, MATERIALS, MOST_MATERIALS, Recipe};
pub use people::player_guild::PlayerGuild;
pub use people::player_statistics::PlayerStatistics;
pub use people::title::Title;
pub use store::promo_code::PromoCode;
pub use store::shop_offer::ShopOffer;
pub use store::shop_settings::ShopSettings;
pub use towers::tower_reward::TowerReward;
pub use towers::tower_settings::{MOST_UPGRADES, TowerSettings};

/// The offers of a shop at most.
pub const MOST_OFFERS: usize = 100;

/// What a form refuses in the words of the bot, which the route says in the language of the
/// server: the key of the text, and what goes in it.
#[derive(Debug)]
pub struct BotRefusal {
    pub text: &'static str,
    pub values: Vec<(&'static str, String)>,
}

impl BotRefusal {
    fn of(text: &'static str, values: &[(&'static str, &str)]) -> Self {
        let values = values
            .iter()
            .map(|(name, value)| (*name, (*value).to_string()));
        Self {
            text,
            values: values.collect(),
        }
    }
}

/// Refuses what was sent, with the text of the key `why`.
fn bad_request(why: &str) -> Failure {
    wrong_saying(&t(why))
}

fn wrong_saying(why: &str) -> Failure {
    Failure::refused(StatusCode::BAD_REQUEST, why)
}

//! Drinking from the bag, or from the menu of the other screens.
use base_discord::requests::messages::Message;
use discord_game_screens::{
    QuickDrinks, Route, Screen, Seat,
    potions::{Origin, asked_by},
};
use discord_shared::{checks::failures::Failed, screens::embeds, sending::calls::ComponentCall};
use guild_adventures::bag_uses::drinking::drink;
use guild_progression::refusals::Stopped;

use crate::{dungeons::CurrentDungeonScreen, hub::HubScreen, journeys::JourneyScreen};

pub(super) trait Drinks {
    /// Drinks a potion, and says what it did.
    fn drink(&self, item_id: &str) -> impl Future<Output = Result<String, Stopped>> + Send;
}

impl Drinks for Seat<'_> {
    async fn drink(&self, item_id: &str) -> Result<String, Stopped> {
        let channel_id = self.call.channel_ids.first().map(String::as_str);
        let drunk = drink(self, item_id, channel_id).await?;
        let potion = &drunk.potion;
        let mut told = self.said_with(
            "rpg_potion_consumed_desc",
            &[
                ("item", &potion.name),
                ("hp", &potion.hp_restore.to_string()),
                ("newHp", &drunk.health.to_string()),
                ("energy", &potion.energy_restore.to_string()),
                ("newEnergy", &drunk.energy.to_string()),
            ],
        );
        let rewards = [
            ("rpg_reward_xp_suffix", "xp", i64::from(drunk.level_xp)),
            ("rpg_reward_clan_points_suffix", "points", drunk.clan_points),
            (
                "rpg_reward_raid_assaults_suffix",
                "assaults",
                i64::from(drunk.assaults),
            ),
        ];
        for (text, name, amount) in rewards {
            if amount > 0 {
                told.push_str(&self.said_with(text, &[(name, &amount.to_string())]));
            }
        }
        Ok(told)
    }
}

/// The menu of the potions: the screen it was on comes back with what the potion did.
pub(super) async fn from_menu(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<(), Failed> {
    let item_id = pressed.values.first().map_or("", String::as_str);
    let done = seat.drink(item_id).await;
    let (origin, need) = asked_by(route);
    match origin {
        Origin::Hub => HubScreen.show_done(seat, done).await,
        Origin::Travel => JourneyScreen.show_done(seat, done).await,
        Origin::Dungeon => CurrentDungeonScreen.show_done(seat, done).await,
        Origin::Alert => {
            let told = match done {
                Ok(told) => told,
                Err(why) => return seat.refuse(why).await,
            };
            // The refusal becomes the report, and keeps the menu while there is something
            // left to drink.
            let title = seat.said("rpg_potion_consumed_title");
            let embed = embeds::success(seat.call.lang, &title, told).await;
            let potions = seat.potions_row(origin, need).await?;
            let message = Message::embed(embed).with_components(potions.into_iter().collect());
            seat.call.update(message).await
        }
    }
}

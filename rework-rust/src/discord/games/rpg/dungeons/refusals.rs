//! What keeps a player out of a dungeon, or of its next floor.
use super::CurrentDungeonScreen;
use crate::fights::CountedDown;
use base_discord::requests::messages::Message;
use discord_game_screens::{QuickDrinks, Screen, Seat, potions::Need};
use discord_shared::{checks::failures::Failed, screens::embeds};
use guild_adventures::dungeons::Barred;

pub(super) trait Explained {
    fn told(&self, seat: &Seat<'_>) -> String;
}

impl Explained for Barred {
    fn told(&self, seat: &Seat<'_>) -> String {
        let counting = |text: &str, name: &str, value: i32| {
            seat.said_with(text, &[(name, &value.to_string())])
        };
        match *self {
            Self::Gone => seat.said("rpg_dungeon_refused_not_found"),
            Self::Disabled => seat.said("rpg_dungeon_refused_disabled"),
            Self::Broken => seat.said("rpg_dungeon_refused_broken"),
            Self::Level(level) => counting("rpg_dungeon_refused_level", "level", level),
            Self::Resting(until) => {
                let until = until.counted_down();
                seat.said_with("rpg_dungeon_refused_cooldown", &[("when", &until)])
            }
            Self::Tired { energy, cost } => {
                let (energy, cost) = (energy.to_string(), cost.to_string());
                let values = [("cost", cost.as_str()), ("energy", energy.as_str())];
                seat.said_with("rpg_dungeon_refused_energy", &values)
            }
            Self::Weak => seat.said("rpg_dungeon_refused_health"),
            Self::Inside => seat.said("rpg_dungeon_refused_active"),
            Self::Expired(minutes) => counting("rpg_dungeon_refused_expired", "minutes", minutes),
            Self::Stale => seat.said("rpg_dungeon_refused_stale"),
        }
    }
}

/// Refuses an entry or a floor. For want of health or energy, with the potions; when the screen
/// was an old one, by drawing it again as things are.
pub(super) async fn refuse(seat: &Seat<'_>, why: Barred) -> Result<(), Failed> {
    let told = why.told(seat);
    let (title, need) = match why {
        // Not by the list, which would end the game: pressing twice must not.
        Barred::Stale | Barred::Inside | Barred::Expired(_) => {
            return CurrentDungeonScreen.show_after(seat, &told).await;
        }
        Barred::Tired { .. } => ("rpg_dungeon_low_energy_title", Some(Need::Energy)),
        Barred::Weak => ("rpg_dungeon_low_hp_title", Some(Need::Health)),
        _ => ("rpg_dungeon_refused_title", None),
    };
    let embed = embeds::failure(seat.call.lang, &seat.said(title), told).await;
    match need {
        Some(need) => seat.refuse_for_want(embed, need).await,
        None => seat.call.answer_privately(&Message::embed(embed)).await,
    }
}

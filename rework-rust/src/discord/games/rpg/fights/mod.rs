//! A fight, turn by turn, and the bosses.
mod boss_fight;
mod boss_room;
mod led_fight;
mod loot_sale;
pub mod prize;
mod report;
mod start;

pub(crate) use self::boss_room::Room;
pub use self::boss_room::{BOSSES, BossRoom};

use runique::prelude::*;

use base_discord::requests::messages::components::{Component, Style};
use discord_game_screens::{Panel, Route, Rpg, Screen, Seat};
use discord_shared::{checks::failures::Failed, sending::calls::ComponentCall};
use guild_adventures::fights::kinds::Blow;

pub(crate) const VICTORY: u32 = 0x57f287;
pub(crate) const DEFEAT: u32 = 0xed4245;

/// `false` for a button that isn't about the fights.
pub async fn pressed(
    seat: &Seat<'_>,
    pressed: &ComponentCall,
    route: &Route<'_>,
) -> Result<bool, Failed> {
    let first = route.part(0);
    match route.action {
        "nav" if first == Some(BOSSES) => {
            let page = route.number(1);
            BossRoom { page }.show(seat).await?;
        }
        "fight" => led_fight::begin(seat, pressed, None).await?,
        "hunt" => led_fight::begin(seat, pressed, first).await?,
        "bossfight" => boss_fight::fight(seat, first.unwrap_or_default()).await?,
        "bossselect" => {
            let chosen = pressed.values.first().map(String::as_str);
            boss_fight::fight(seat, chosen.unwrap_or_default()).await?;
        }
        loot_sale::SELL => loot_sale::sell(seat, pressed, route).await?,
        action => match action.strip_prefix(led_fight::PREFIX) {
            Some(action) => led_fight::play(seat, pressed, action).await?,
            None => return Ok(false),
        },
    }
    Ok(true)
}

/// What the fights say alike, whoever leads them.
pub(crate) trait FightTexts {
    /// Under a fight that is over: a boss is chosen in their room, so it leads back there.
    fn back_row(&self, is_boss: bool) -> Component;

    /// After the damage of a blow, nothing for a plain one.
    fn critical(&self, is_critical: bool) -> String;

    /// How many turns a fight against `foe` took, then its last blows.
    fn last_blows(&self, blows: &[Blow], foe: &str, shown: usize) -> String;

    /// The field of the level they reached.
    fn level_reached(&self, level: Option<i32>) -> Option<(String, String, bool)>;
}

impl FightTexts for Seat<'_> {
    fn back_row(&self, is_boss: bool) -> Component {
        if !is_boss {
            return Rpg::home_row(self);
        }
        let looks = ("rpgBack", "rpg_fight_back_bosses");
        let back = Rpg::button(self, Style::Secondary, looks, "nav", &[BOSSES]);
        Component::buttons(vec![back])
    }

    fn critical(&self, is_critical: bool) -> String {
        if is_critical {
            self.said("rpg_fight_critical_suffix")
        } else {
            String::new()
        }
    }

    fn last_blows(&self, blows: &[Blow], foe: &str, shown: usize) -> String {
        let turns = blows.len().to_string();
        let mut told = self.said_with("rpg_boss_combat_summary_label", &[("turns", &turns)]);
        let you = self.said("rpg_boss_you_label");
        for blow in &blows[blows.len().saturating_sub(shown)..] {
            let who = if blow.is_players { you.as_str() } else { foe };
            let critical = self.critical(blow.is_critical);
            let damage = blow.damage.to_string();
            let values = [
                ("who", who),
                ("dmg", damage.as_str()),
                ("crit", critical.as_str()),
            ];
            told.push('\n');
            told.push_str(&self.said_with("rpg_boss_turn_log", &values));
        }
        told
    }

    fn level_reached(&self, level: Option<i32>) -> Option<(String, String, bool)> {
        let level = level?.to_string();
        let reached = self.said_with("rpg_fight_field_levelup_desc", &[("level", &level)]);
        Some((self.said("rpg_fight_field_levelup"), reached, false))
    }
}

pub trait CountedDown {
    /// An instant as Discord counts down to it.
    fn counted_down(&self) -> String;
}

impl CountedDown for NaiveDateTime {
    fn counted_down(&self) -> String {
        format!("<t:{}:R>", self.and_utc().timestamp())
    }
}

//! How a game ended, and all it paid.
use super::{
    DUNGEONS,
    loot::{Labelled, Logged},
};
use crate::fights::{DEFEAT, FightTexts, VICTORY, prize::PrizeText};
use base_discord::requests::messages::{
    Embed,
    components::{Component, Style},
};
use discord_game_screens::{GameText, Panel, Rpg, Seat, View};
use guild_adventures::{
    dungeons::{
        floor_fight::FloorFight,
        settlement::{Outcome, Paid, Settlement},
    },
    fights::creatures::Prey,
};
use guild_progression::players::Playing;

/// The fields under it share the 4,000 characters of a message.
const LONGEST_TEXT: usize = 2_500;
const LONGEST_FIELD: usize = 1_024;

pub(super) trait Settled {
    /// `fight` when the game ended with a floor.
    fn view(&self, seat: &Seat<'_>, fight: Option<&FloorFight>) -> View;
}

impl Settled for Settlement {
    fn view(&self, seat: &Seat<'_>, fight: Option<&FloorFight>) -> View {
        let title = match self.outcome {
            Outcome::Completed => "rpg_dungeon_completed_title",
            Outcome::Left => "rpg_dungeon_left_title",
            Outcome::Defeated => "rpg_dungeon_defeat_title",
        };
        let (emoji, name) = (self.dungeon.emoji.as_str(), self.dungeon.name.as_str());
        let mut description = summary(seat, self, fight);
        if let Some(fight) = fight {
            description.push_str(&format!("\n\n{}", fight.log(seat)));
        }
        let mut embed = Embed {
            title: seat.said_with(title, &[("emoji", emoji), ("name", name)]),
            description: Some(description.shortened(LONGEST_TEXT)),
            color: VICTORY,
            ..Embed::default()
        };
        if self.outcome == Outcome::Defeated {
            embed.color = DEFEAT;
        } else {
            embed.fields = paid(seat, &self.paid);
        }
        // Its coins, its experience and its item are among the others.
        let chest = self.chest.written(seat);
        if !chest.is_empty() {
            let name = seat.said("rpg_dungeon_field_chest");
            embed.fields.push((name, chest, false));
        }
        if let Some(prize) = &self.first {
            let mut prize = prize.written(seat);
            if prize.is_empty() {
                prize = seat.said("rpg_dungeon_first_clear_no_bounty");
            }
            let name = seat.said("rpg_dungeon_field_first_clear");
            embed.fields.push((name, prize, false));
        }
        embed.fields.extend(seat.level_reached(self.level));

        let looks = ("rpgBoss", "rpg_dungeon_back_btn");
        let back = Rpg::button(seat, Style::Primary, looks, "nav", &[DUNGEONS]);
        let row = Component::buttons(vec![back, Rpg::home_button(seat)]);
        View::of_embeds(vec![embed]).with_rows([row])
    }
}

fn summary(seat: &Seat<'_>, ended: &Settlement, fight: Option<&FloorFight>) -> String {
    let (total, cleared) = (ended.total_floors.to_string(), ended.floors_cleared);
    match ended.outcome {
        Outcome::Completed => {
            seat.said_with("rpg_dungeon_completed_desc", &[("floors", total.as_str())])
        }
        Outcome::Left => {
            let cleared = cleared.to_string();
            let values = [("floors", cleared.as_str()), ("total", total.as_str())];
            seat.said_with("rpg_dungeon_left_desc", &values)
        }
        Outcome::Defeated => {
            let boss = fight.map_or_else(String::new, |fight| fight.boss.signed());
            let floor = (fight.map_or(cleared, |fight| fight.floor) + 1).to_string();
            let values = [("boss", boss.as_str()), ("floor", floor.as_str())];
            seat.said_with("rpg_dungeon_defeat_desc", &values)
        }
    }
}

fn paid(seat: &Seat<'_>, paid: &Paid) -> Vec<(String, String, bool)> {
    let currency = seat.settings().currency_emoji.as_str();
    let coins = seat.said_with("rpg_fight_field_coins_earned", &[("emoji", currency)]);
    let xp = seat.said("rpg_fight_field_xp_earned");
    let mut fields = vec![
        (xp, format!("+{}", paid.xp), true),
        (coins, format!("+{}", paid.coins), true),
    ];
    if !paid.items.is_empty() {
        let items = paid.items.iter().map(|handed| {
            let label = handed.stack.label();
            if handed.is_given {
                label
            } else {
                seat.said_with("rpg_dungeon_item_missing", &[("item", &label)])
            }
        });
        let items: Vec<String> = items.collect();
        let items = items.join("\n").shortened(LONGEST_FIELD);
        fields.push((seat.said("rpg_dungeon_field_items"), items, false));
    }
    fields
}

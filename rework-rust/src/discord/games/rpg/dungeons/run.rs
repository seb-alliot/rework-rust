//! A game under way, with what became of the floor that just fell.
use runique::prelude::*;

use super::loot::{Labelled, Logged};
use base_discord::requests::messages::{
    Embed,
    components::{Button, Component, Style},
};
use discord_game_screens::{
    GameIcons, GameText, Panel, QuickDrinks, Rpg, Seat, View,
    icons::colors,
    potions::{Need, Origin},
};
use guild_adventures::{
    dungeons::{
        floor_fight::{FloorFight, Gains},
        floors::Floor,
        loot::{Loot, Stack},
        runs::Run,
    },
    fights::kinds::Armed,
};
use guild_progression::{game_rules::DUNGEON_PATIENCE, players::Playing};
use guild_rpg::chance::js_numbers::rounded;

/// Discord holds 4,000 characters in a message, the title and the buttons included.
const LONGEST_TEXT: usize = 3_500;

pub(super) trait UnderWay {
    fn view(
        &self,
        seat: &Seat<'_>,
        fight: Option<&FloorFight>,
    ) -> impl Future<Output = Result<View, DbErr>> + Send;
}

impl UnderWay for Run {
    async fn view(&self, seat: &Seat<'_>, fight: Option<&FloorFight>) -> Result<View, DbErr> {
        let player = seat.player().await?;
        let most = seat.armed(&player).await?.statistics.max_health;
        let most = rounded(most) as i64;
        let (row, dungeon) = (&self.row, &self.dungeon);
        let floors = self.floors();
        let cleared = usize::try_from(row.floors_cleared).unwrap_or(0);
        let next = Ord::min(cleared + 1, floors.len()).to_string();

        let mut parts = Vec::new();
        match fight.and_then(|fight| Some((fight, fight.gains.as_ref()?))) {
            Some((fight, gains)) => {
                parts.push(won(seat, fight, gains));
                parts.push(fight.log(seat));
            }
            None if !dungeon.description.is_empty() => parts.push(dungeon.description.clone()),
            None => {}
        }
        parts.push(climbed(seat, &floors, cleared));
        let health = Ord::min(player.health.into(), most);
        parts.push(format!(
            "{}\n{}",
            seat.said("rpg_dungeon_hp_label"),
            seat.emojis.health_in_fight(health, most)
        ));
        let mut pending = format!(
            "{}\n{}",
            seat.said("rpg_dungeon_pending_label"),
            seat.pending(row.xp_earned, row.coins_earned)
        );
        let items = Stack::all_of(Loot::all_in(&row.loot));
        if !items.is_empty() {
            let items: Vec<String> = items.iter().map(Labelled::label).collect();
            pending.push_str(&format!("\n{}", items.join(", ")));
        }
        parts.push(pending);
        let minutes = seat.rule(DUNGEON_PATIENCE).to_string();
        let rules = seat.said_with("rpg_dungeon_run_rules", &[("minutes", &minutes)]);
        parts.push(format!("-# {rules}"));

        let total = floors.len().to_string();
        let values = [
            ("emoji", dungeon.emoji.as_str()),
            ("name", dungeon.name.as_str()),
            ("floor", next.as_str()),
            ("total", total.as_str()),
        ];
        let embed = Embed {
            title: seat.said_with("rpg_dungeon_run_title", &values),
            description: Some(parts.join("\n\n").shortened(LONGEST_TEXT)),
            color: colors::COMBAT,
            ..Embed::default()
        };

        let has_boss = floors
            .get(cleared)
            .is_some_and(|floor| floor.boss.is_some());
        let floor = row.floors_cleared.to_string();
        let id = Rpg::id(seat, "dgfight", &[&row.id, &floor]);
        let label = seat.said_with("rpg_dungeon_fight_btn", &[("floor", &next)]);
        let fight = Button::new(Style::Danger, id, label);
        let fight = fight.with_emoji(&seat.emojis.icon("rpgFight"));
        let looks = ("rpgBag", "rpg_dungeon_leave_btn");
        let leave = Rpg::button(seat, Style::Success, looks, "dgleave", &[&row.id]);
        // No way back to the first screen: leaving this one ends the game, so the only way out
        // is the button that says so.
        let actions = Component::buttons(vec![fight.disabled(!has_boss), leave]);
        let potions = seat.potions_row(Origin::Dungeon, Need::Health).await?;
        let rows = [actions].into_iter().chain(potions);
        Ok(View::of_embeds(vec![embed]).with_rows(rows))
    }
}

fn won(seat: &Seat<'_>, fight: &FloorFight, gains: &Gains) -> String {
    let boss = &fight.boss;
    let floor = (fight.floor + 1).to_string();
    let values = [
        ("floor", floor.as_str()),
        ("emoji", boss.emoji.as_str()),
        ("name", boss.name.as_str()),
    ];
    let won = seat.said_with("rpg_dungeon_floor_won", &values);
    let mut told = format!("{won}\n-# {}", seat.pending(gains.xp, gains.coins));
    if let Some(drop) = &gains.drop {
        let drop = seat.said_with("rpg_dungeon_floor_drop", &[("item", &drop.label())]);
        told.push_str(&format!(" · {drop}"));
    }
    told
}

/// Every floor: those that fell, the one to fight, those behind it.
fn climbed(seat: &Seat<'_>, floors: &[Floor<'_>], cleared: usize) -> String {
    let mut told = seat.said("rpg_dungeon_floors_label");
    for (at, floor) in floors.iter().enumerate() {
        let mark = seat.emojis.icon(match at.cmp(&cleared) {
            std::cmp::Ordering::Less => "success",
            std::cmp::Ordering::Equal => "rpgFight",
            std::cmp::Ordering::Greater => "lock",
        });
        let index = (at + 1).to_string();
        let line = match floor.boss {
            Some(boss) => {
                let level = boss.level.to_string();
                let values = [
                    ("mark", mark.as_str()),
                    ("index", index.as_str()),
                    ("emoji", boss.emoji.as_str()),
                    ("name", boss.name.as_str()),
                    ("level", level.as_str()),
                ];
                seat.said_with("rpg_dungeon_floor_line", &values)
            }
            None => {
                let values = [
                    ("mark", mark.as_str()),
                    ("index", index.as_str()),
                    ("name", floor.boss_name),
                ];
                seat.said_with("rpg_dungeon_floor_missing", &values)
            }
        };
        told.push('\n');
        told.push_str(&line);
    }
    told
}

trait Pending {
    /// Experience and coins that wait for the player to go out.
    fn pending(&self, xp: i32, coins: i32) -> String;
}

impl Pending for Seat<'_> {
    fn pending(&self, xp: i32, coins: i32) -> String {
        let (xp, coins) = (xp.to_string(), coins.to_string());
        let values = [
            ("xp", xp.as_str()),
            ("coins", coins.as_str()),
            ("currency", self.settings().currency_emoji.as_str()),
        ];
        self.said_with("rpg_dungeon_pending_value", &values)
    }
}

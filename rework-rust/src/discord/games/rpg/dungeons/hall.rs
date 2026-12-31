//! The dungeons of a server, each with what it asks and what it holds.
use runique::prelude::*;

use super::{refusals::Explained, settlement::Settled};
use crate::{
    bag_screens::pages::Paged,
    fights::{CountedDown, Room, prize::PrizeText},
};
use base_discord::requests::messages::components::{Accessory, Button, Component, Style, Text};
use discord_game_screens::{GameIcons, GameText, Panel, Rpg, Screen, Seat, View, icons::colors};
use entities_games::rpg_dungeon::Model as Dungeon;
use guild_adventures::{
    dungeons::{
        Barred, Halted,
        clear::FirstClear,
        floors::Playable,
        hall::{Hall, Listed},
        runs,
    },
    fights::{
        first_victory::{FirstVictory, Prize, Promise},
        outcome::USUAL_ITEM,
    },
};
use guild_progression::{game_rules::DUNGEON_PATIENCE, players::Playing, refusals::Stopped};

/// What `rpg:nav:` calls the list.
pub const DUNGEONS: &str = "dungeon";
/// Discord holds 4,000 characters in a message: four of the longest and the top fit.
const DUNGEONS_PER_PAGE: usize = 4;
const LONGEST_LINE: usize = 750;
const LONGEST_DESCRIPTION: usize = 150;

pub struct DungeonHall {
    /// From zero; brought back within the pages there are.
    pub page: i32,
}

impl Room for DungeonHall {
    const NAME: &'static str = DUNGEONS;
}

impl Screen for DungeonHall {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        if !seat.settings().rpg_enabled {
            let why = ("rpg_travel_disabled_title", "rpg_boss_disabled_desc");
            return Ok(Self::nothing(seat, why).await);
        }
        // Coming here with a game under way is having left it: it is paid as such.
        let mut note = String::new();
        if let Some(run_id) = runs::open_id(seat).await? {
            match runs::leave(seat, &run_id).await {
                Ok(settlement) => {
                    let left = seat.said("rpg_dungeon_left_by_navigation");
                    return Ok(settlement.view(seat, None).with_note(&left));
                }
                Err(Halted::Barred(why @ Barred::Expired(_))) => note = why.told(seat),
                Err(Halted::Barred(_)) => {}
                Err(Halted::Database(error)) => return Err(error.into()),
            }
        }
        Ok(self.list(seat).await?.with_note(&note))
    }
}

impl DungeonHall {
    async fn list(&self, seat: &Seat<'_>) -> Result<View, DbErr> {
        let (hall, player) = tokio::try_join!(Hall::of(seat), seat.player())?;
        if hall.dungeons.is_empty() {
            let why = ("rpg_dungeon_none_title", "rpg_dungeon_none_desc");
            return Ok(Self::nothing(seat, why).await);
        }
        let minutes = seat.rule(DUNGEON_PATIENCE).to_string();
        let energy = player.energy.to_string();
        let mut parts = vec![
            Component::text(format!(
                "## {} {}\n{}\n{} {}  ·  {} {}",
                seat.emojis.icon("rpgBoss"),
                seat.said("rpg_dungeon_hall_title"),
                seat.said_with("rpg_dungeon_hall_intro", &[("minutes", &minutes)]),
                seat.emojis.icon("rpgEnergy"),
                seat.said_with("rpg_dungeon_hall_energy", &[("energy", &energy)]),
                seat.emojis.icon("rpgHp"),
                player.health,
            )),
            Component::separator(true),
        ];
        let page = hall.dungeons.page(self.page, DUNGEONS_PER_PAGE);
        parts.extend(page.shown.iter().map(|listed| {
            // Want of energy or health closes nothing: the click then offers the potions.
            let is_open = hall.is_open(listed, player.level);
            let id = Rpg::id(seat, "dgenter", &[&listed.dungeon.id]);
            let button = Button::new(Style::Danger, id, seat.said("rpg_dungeon_enter_btn"));
            let line = told(seat, &hall, listed, player.level).shortened(LONGEST_LINE);
            let button = Accessory::Button(button.disabled(!is_open));
            Component::section(vec![Text::new(line)], button)
        }));
        let turning = Self::turning_row(seat, page.number, page.count);
        Ok(View::of_parts(colors::COMBAT, parts).with_rows([turning]))
    }
}

fn told(seat: &Seat<'_>, hall: &Hall, listed: &Listed, level: i32) -> String {
    let dungeon = &listed.dungeon;
    let floors = hall.floors_of(listed);
    let asked = [
        ("floors", floors.len().to_string()),
        ("level", dungeon.level_required.to_string()),
        ("energy", dungeon.energy_cost.to_string()),
    ];
    let asked = asked
        .each_ref()
        .map(|(name, value)| (*name, value.as_str()));
    let mut meta = seat.said_with("rpg_dungeon_meta", &asked);
    if listed.clears > 0 {
        let count = listed.clears.to_string();
        let clears = seat.said_with("rpg_dungeon_clears", &[("count", &count)]);
        meta.push_str(&format!(" · {clears}"));
    }
    let bosses = floors.iter().map(|floor| match floor.boss {
        Some(boss) => boss.emoji.clone(),
        None => seat.emojis.icon("lock"),
    });
    let bosses: Vec<String> = bosses.collect();

    let mut lines = vec![format!("{} **{}**", dungeon.emoji, dungeon.name)];
    if !dungeon.description.is_empty() {
        lines.push(dungeon.description.shortened(LONGEST_DESCRIPTION));
    }
    lines.push(status(seat, listed, floors.are_playable(), level));
    lines.push(format!("-# {meta}"));
    lines.push(format!("-# {}", bosses.join(" ")));
    lines.extend(rewards(seat, listed));
    lines.join("\n")
}

fn status(seat: &Seat<'_>, listed: &Listed, is_playable: bool, level: i32) -> String {
    let level_required = listed.dungeon.level_required;
    let (icon, told) = if !is_playable {
        ("lock", seat.said("rpg_dungeon_status_broken"))
    } else if level < level_required {
        let asked = level_required.to_string();
        let locked = seat.said_with("rpg_dungeon_status_locked", &[("level", &asked)]);
        ("lock", locked)
    } else if let Some(until) = listed.opens_at {
        let until = until.counted_down();
        let resting = seat.said_with("rpg_dungeon_status_cooldown", &[("when", &until)]);
        ("rpgRest", resting)
    } else {
        ("success", seat.said("rpg_dungeon_status_ready"))
    };
    format!("{} {told}", seat.emojis.icon(icon))
}

/// The chest, then who was first or the prize that still waits for them.
fn rewards(seat: &Seat<'_>, listed: &Listed) -> Vec<String> {
    let dungeon = &listed.dungeon;
    let mut lines = Vec::new();
    let chest = chest_of(dungeon).as_prize(listed.chest_title.as_ref());
    let chest = chest.written(seat);
    if !chest.is_empty() {
        let chest = seat.said_with("rpg_dungeon_chest_line", &[("reward", &chest)]);
        lines.push(format!("-# {chest}"));
    }
    let first = FirstClear {
        dungeon,
        lang: seat.call.lang,
    };
    let promised = first.promised();
    if let Some(user_id) = dungeon.first_clear_user_id.as_deref() {
        let user = format!("<@{user_id}>");
        let first = seat.said_with("rpg_dungeon_first_clear_line", &[("user", &user)]);
        lines.push(format!("-# {first}"));
    } else if !promised.is_empty() {
        let bounty = promised.as_prize(listed.first_title.as_ref()).written(seat);
        let values = [("reward", bounty.as_str())];
        let bounty = seat.said_with("rpg_dungeon_first_clear_bounty_line", &values);
        lines.push(format!("-# {bounty}"));
    }
    lines
}

fn chest_of(dungeon: &Dungeon) -> Promise<'_> {
    let item_name = dungeon.completion_item_name.as_deref();
    Promise {
        coins: dungeon.completion_coins,
        xp: dungeon.completion_xp,
        item_name: item_name.filter(|name| !name.is_empty()),
        team_points: 0,
        role_id: dungeon.completion_role_id.as_deref(),
        title_id: dungeon.completion_title_id.as_deref(),
    }
}

trait Promised {
    /// As if it were given, to be written the same way.
    fn as_prize(&self, title_name: Option<&String>) -> Prize;
}

impl Promised for Promise<'_> {
    fn as_prize(&self, title_name: Option<&String>) -> Prize {
        let item = self.item_name;
        Prize {
            coins: self.coins.into(),
            xp: self.xp.into(),
            item: item.map(|name| (USUAL_ITEM.to_string(), name.to_string())),
            role_id: self.role_id.map(ToString::to_string),
            title_name: title_name.cloned(),
            ..Prize::default()
        }
    }
}

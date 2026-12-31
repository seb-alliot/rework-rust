//! The top of every screen of a climb: the floor, what it asks for, the health and what the
//! player carries.
use base_discord::server_content::emojis::Emojis;
use discord_game_screens::GameIcons;
use guild_rpg::{
    chance::js_numbers::rounded,
    tower::{
        choices::{Mood, RoomKind},
        engine::{
            HEAT_SHARDS, fighting_stats_of, mood_of,
            state::{ClimbState, Place, Weather},
        },
        map::Room,
        numbers::{blessings::blessing, gear::Slot},
    },
};

use super::{
    gear::worn_at,
    names::{TowerNames, slot_icon},
    page::Page,
};
use crate::home::look::{TowerLook, percent};

/// The steps left before the stairs fall, zero once they did.
pub(super) fn steps_left(place: &Place, room: &Room) -> i32 {
    Ord::max(0, room.collapse_steps - place.steps)
}

/// The health of a fighter, whose numbers are whole.
pub(super) fn health_bar(emojis: &Emojis, health: f64, most: f64) -> String {
    emojis.health_in_fight(health as i64, most as i64)
}

/// The blessings received, one by line, with their rank and what they do.
pub(super) fn blessing_lines(page: &Page<'_>) -> Vec<String> {
    let received = page.climb.blessings.iter();
    let lines = received.filter_map(|(id, rank)| {
        let known = blessing(id).filter(|_| *rank > 0)?;
        let (icon, name) = (page.seat.icon(known.icon), page.seat.blessing(id));
        let (most, about) = (known.max_rank, page.seat.about("blessing", id));
        Some(format!("-# {icon} **{name}** {rank}/{most} — {about}"))
    });
    lines.collect()
}

/// What the floor asks for, always told: under the fog the exit is only seen from near.
fn objective(page: &Page<'_>) -> Option<String> {
    let seat = page.seat;
    let place = page.climb.map.as_ref()?;
    let exit = place.layout.exit()?;
    let locks = place.layout.locks(&place.cleared);
    Some(match exit.kind {
        RoomKind::Stairs => seat.told(
            "tower_objective_stairs",
            &[("found", &locks.keys_found), ("needed", &locks.keys_needed)],
        ),
        RoomKind::Gate => seat.told(
            "tower_objective_gate",
            &[("lit", &locks.seals_lit), ("needed", &locks.seals_needed)],
        ),
        RoomKind::Exit => seat.said("tower_objective_exit"),
        RoomKind::Collapse => match steps_left(place, exit) {
            0 => seat.said("tower_objective_collapsed"),
            steps => seat.told("tower_objective_collapse", &[("steps", &steps)]),
        },
        RoomKind::Toll => seat.told(
            "tower_objective_toll",
            &[("gold", &exit.toll_gold), ("coin", &seat.coin())],
        ),
        _ => seat.said("tower_objective_boss"),
    })
}

/// The icons of the blessings, with the rank of those received twice.
fn blessing_icons(page: &Page<'_>) -> String {
    let received = page.climb.blessings.iter();
    let icons = received.filter_map(|(id, rank)| {
        let icon = page.seat.icon(blessing(id)?.icon);
        Some(if *rank > 1 {
            format!("{icon}×{rank}")
        } else {
            icon
        })
    });
    icons.collect::<Vec<String>>().join(" ")
}

/// The numbers are those of a fight: a flooded floor slows down, and shows it.
pub(super) fn status(page: &Page<'_>) -> Vec<String> {
    let (seat, climb) = (page.seat, page.climb);
    let stats = fighting_stats_of(climb).core;
    let name = climb.map.as_ref().map(|place| place.layout.name.as_str());
    let title = seat.floor_title(page.under_way.run.floor, name.unwrap_or_default());
    let mut lines = vec![seat.header(&page.rules, &title)];
    if let Some(objective) = objective(page) {
        lines.push(format!("{} {objective}", seat.icon("rpgMap")));
    }
    lines.push(health_bar(&seat.emojis, climb.hp, stats.max_health));
    lines.push(format!(
        "{} {} · {} {} · {} {} · {} {}",
        seat.icon("rpgAtk"),
        stats.attack,
        seat.icon("rpgDef"),
        stats.defense,
        seat.icon("rpgSpd"),
        stats.speed,
        seat.icon("rpgCrit"),
        percent(stats.critical_chance),
    ));
    let shard = seat.shard(&page.rules);
    let shards = seat.told(
        "tower_run_shards",
        &[("shards", &climb.shards), ("emoji", &shard)],
    );
    lines.push(format!(
        "{} {} · {} {} · {shards}",
        seat.coin(),
        climb.gold,
        seat.icon("rpgPotion"),
        climb.potions,
    ));
    for slot in [Slot::Weapon, Slot::Armor, Slot::Relic] {
        let worn = worn_at(&climb.gear, slot).map_or("—", |gear| gear.name.as_str());
        let (icon, slot) = (seat.icon(slot_icon(slot)), seat.slot(slot));
        lines.push(format!("-# {icon} {slot} : {worn}"));
    }
    lines.extend(effects(page));
    lines
}

/// What weighs on the climb, in small: only what there is.
fn effects(page: &Page<'_>) -> Vec<String> {
    let (seat, climb) = (page.seat, page.climb);
    let small = |icon: &str, told: String| format!("-# {} {told}", seat.icon(icon));
    let mut lines = Vec::new();
    let blessings = blessing_icons(page);
    if !blessings.is_empty() {
        let told = seat.told("tower_run_blessings", &[("list", &blessings)]);
        lines.push(format!("-# {told}"));
    }
    if !climb.heat.is_empty() {
        lines.push(small("warning", heat(page, climb)));
    }
    if climb.safe_leave {
        lines.push(small("success", seat.said("tower_run_safe")));
    }
    let mood = mood_of(climb);
    if mood != Mood::None {
        let (name, about) = (seat.mood(mood), seat.mood_about(mood));
        lines.push(small("rpgMap", format!("**{name}** : {about}")));
    }
    if climb.has_ally {
        lines.push(small("rpgClan", seat.said("tower_run_ally")));
    }
    if climb.burned > 0.0 {
        let told = seat.told("tower_run_burned", &[("hp", &climb.burned)]);
        lines.push(small("warning", told));
    }
    if let Some(Weather::MistLifted) = climb.weather {
        lines.push(small("rpgMap", seat.said("tower_run_mist_lifted")));
    }
    lines
}

fn heat(page: &Page<'_>, climb: &ClimbState) -> String {
    let names = climb.heat.iter().map(|heat| page.seat.heat(*heat));
    let names: Vec<String> = names.collect();
    let more = rounded(HEAT_SHARDS * climb.heat.len() as f64 * 100.0);
    page.seat.told(
        "tower_run_heat",
        &[("list", &names.join(", ")), ("percent", &more)],
    )
}

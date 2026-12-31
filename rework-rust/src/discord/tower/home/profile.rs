//! What the first screen tells of the tower, of the climber, and of what they would enter
//! with.
use discord_game_screens::Seat;
use entities_games::rpg_tower_profile::Model as Climber;
use guild_economy::tower::{
    climbs::{Entry, PlayedTower},
    settings::TowerRules,
};
use guild_progression::players::Playing;
use guild_rpg::tower::map::drawn_floors;

use super::{
    look::{TowerLook, percent},
    pictures::TowerPanel,
    sheet::Sheet,
};

pub(super) fn about(seat: &Seat<'_>, tower: &PlayedTower, sheet: &mut Sheet) {
    let rules = tower.rules();
    let told = match drawn_floors(&tower.floors) {
        0 => seat.said("tower_rules_generated"),
        floors => seat.told("tower_rules_map", &[("floors", &floors)]),
    };
    let description = if rules.description.is_empty() {
        seat.said("tower_default_description")
    } else {
        rules.description.to_string()
    };
    let header = seat.header(&rules, "");
    sheet.lines(&[header, description, format!("-# {told}")]);
}

/// Beside the tower, whose best floor is lit.
pub(super) fn panel(seat: &Seat<'_>, climber: &Climber, rules: &TowerRules<'_>) -> TowerPanel {
    let (best, all_time) = (&climber.best_floor, &climber.best_floor_all_time);
    TowerPanel {
        title: seat.told("tower_panel_record", &[("floors", best)]),
        lines: vec![
            seat.told("tower_panel_all_time", &[("floors", all_time)]),
            seat.told("tower_panel_runs", &[("runs", &climber.total_runs)]),
            seat.told(
                "tower_panel_shards",
                &[
                    ("shards", &climber.shards),
                    ("currency", &rules.currency_name),
                ],
            ),
        ],
    }
}

pub(super) fn climber_lines(
    seat: &Seat<'_>,
    climber: &Climber,
    rules: &TowerRules<'_>,
) -> Vec<String> {
    let title = seat.said("tower_home_profile_title");
    vec![
        format!("### {title}"),
        seat.told(
            "tower_home_profile_line",
            &[
                ("emoji", &seat.shard(rules)),
                ("trophy", &seat.icon("trophy")),
                ("shards", &climber.shards),
                ("currency", &rules.currency_name),
                ("best", &climber.best_floor),
                ("allTime", &climber.best_floor_all_time),
                ("runs", &climber.total_runs),
            ],
        ),
    ]
}

/// What they would enter with today.
pub(super) fn entry_lines(seat: &Seat<'_>, entry: &Entry, rules: &TowerRules<'_>) -> Vec<String> {
    let mode = if entry.mode == "RESET" {
        "tower_home_mode_reset"
    } else {
        "tower_home_mode_compressed"
    };
    let (stats, outside) = (&entry.stats, &entry.character);
    let outside = seat.told(
        "tower_home_main_stats",
        &[
            ("atk", &outside.attack),
            ("def", &outside.defense),
            ("spd", &outside.speed),
            ("hp", &outside.max_health),
        ],
    );
    let mut lines = vec![
        format!("### {}", seat.said("tower_home_entry_title")),
        format!("-# {}", seat.said(mode)),
        format!(
            "{} **{}** · {} **{}** · {} **{}** · {} **{}** · {} **{}**",
            seat.icon("rpgAtk"),
            stats.attack,
            seat.icon("rpgDef"),
            stats.defense,
            seat.icon("rpgSpd"),
            stats.speed,
            seat.icon("rpgHp"),
            stats.max_health,
            seat.icon("rpgCrit"),
            percent(stats.critical_chance),
        ),
        format!("-# {outside}"),
    ];
    let title = entry.title.as_ref();
    let title = title.map(|title| seat.told("tower_home_title", &[("title", title)]));
    let class = entry.class.map(|class| class.name.to_string());
    let who: Vec<String> = class.into_iter().chain(title).collect();
    if !who.is_empty() {
        lines.push(who.join(" · "));
    }
    let skills = entry.skills.iter();
    let names: Vec<String> = skills
        .map(|skill| format!("{} {}", skill.emoji, skill.name))
        .collect();
    let names = if names.is_empty() {
        let level = seat.rule("classUnlockLevel");
        seat.told("tower_home_no_skills", &[("level", &level)])
    } else {
        names.join(" · ")
    };
    lines.push(seat.told("tower_home_skills", &[("skills", &names)]));
    let prices = entry.skills.iter();
    let prices = prices.map(|skill| skill.price(rules.skill_price));
    if let Some(price) = prices.min() {
        let told = seat.told(
            "tower_home_skills_price",
            &[("price", &price), ("emoji", &seat.shard(rules))],
        );
        lines.push(format!("-# {told}"));
    }
    let potions = seat.told("tower_home_potions", &[("count", &entry.potions)]);
    lines.push(format!("{} {potions}", seat.icon("rpgPotion")));
    if entry.gold > 0.0 {
        let gold = seat.told("tower_home_gold", &[("count", &entry.gold)]);
        lines.push(format!("{} {gold}", seat.coin()));
    }
    lines
}

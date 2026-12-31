//! A fight: the opponent, what the last turns did, and what can be done.
use std::fmt::Display;

use base_discord::requests::messages::components::{Component, Style};
use discord_game_screens::Seat;
use guild_rpg::tower::{
    choices::FoeRank,
    engine::{encounter::Encounter, is_too_weak_for_auto, may_flee, notices::LogEntry},
};

use super::{names::TowerNames, page::Page, status::health_bar, ways::power_line};
use crate::home::{look::TowerLook, sheet::Sheet};

/// The skills shown, which is all a row holds.
const SKILLS_SHOWN: usize = 5;

pub(super) fn draw(page: &Page<'_>, foe: &Encounter, sheet: &mut Sheet) -> Vec<Component> {
    sheet.lines(&opponent(page, foe));
    let (seat, climb) = (page.seat, page.climb);
    let button = |code: &str, style: Style, icon: &str, label: &str| {
        page.act(code, style, icon, &seat.said(label))
    };
    let guard = if foe.is_charging {
        Style::Success
    } else {
        Style::Secondary
    };
    let mut buttons = vec![button(
        "atk",
        Style::Primary,
        "rpgAtk",
        "rpg_fight_btn_attack",
    )];
    // Only against a plain monster, and never with little health.
    if foe.rank == FoeRank::Combat {
        let auto = button("au", Style::Primary, "rpgNext", "tower_btn_auto");
        buttons.push(auto.disabled(is_too_weak_for_auto(climb)));
    }
    buttons.push(button("def", guard, "rpgDef", "rpg_fight_btn_defend"));
    buttons.push(page.potion());
    if may_flee(climb, foe) {
        buttons.push(button("fl", Style::Danger, "rpgLeave", "tower_btn_flee"));
    }
    let mut rows = vec![Component::buttons(buttons)];
    if !climb.skills.is_empty() {
        let skills = climb.skills.iter().take(SKILLS_SHOWN).map(|skill| {
            let wait = foe.cooldowns.get(&skill.id).copied().unwrap_or(0);
            let label = if wait > 0 {
                format!("{} ({wait})", skill.name)
            } else {
                skill.name.clone()
            };
            let code = format!("s-{}", skill.id);
            page.act_with(&code, Style::Success, &skill.emoji, &label)
                .disabled(wait > 0)
        });
        rows.push(Component::buttons(skills.collect()));
    }
    rows
}

fn opponent(page: &Page<'_>, foe: &Encounter) -> Vec<String> {
    let seat = page.seat;
    let mut lines = Vec::new();
    if let Some(trial) = page.climb.trial {
        let waves: [(&str, &dyn Display); 2] = [("wave", &trial.wave), ("waves", &trial.waves)];
        let told = seat.told("tower_combat_trial", &waves);
        let last = if trial.wave == trial.waves {
            format!(" · {}", seat.said("tower_combat_trial_last"))
        } else {
            String::new()
        };
        lines.push(format!("{} **{told}**{last}", seat.icon("rpgWar")));
    }
    if foe.is_mimic && foe.log.is_empty() {
        let told = seat.said("tower_combat_mimic");
        lines.push(format!("{} **{told}**", seat.icon("rpgChest")));
    }
    let rank = match foe.rank {
        FoeRank::Boss => format!(" {}", seat.icon("crown")),
        FoeRank::Elite => format!(" {}", seat.icon("rpgBoss")),
        FoeRank::Combat => String::new(),
    };
    let icon = seat.foe_icon(&foe.emoji, foe.rank);
    lines.push(format!("### {icon} {}{rank}", foe.name));
    lines.push(health_bar(&seat.emojis, foe.health, foe.max_health));
    let rage = if foe.is_enraged {
        format!(" · **{}**", seat.said("tower_combat_enraged"))
    } else {
        String::new()
    };
    lines.push(format!(
        "-# {} {} · {} {} · {} {}{rage}",
        seat.icon("rpgAtk"),
        foe.attack,
        seat.icon("rpgDef"),
        foe.defense,
        seat.icon("rpgSpd"),
        foe.speed,
    ));
    let strengths = strengths(seat, foe).into_iter();
    lines.extend(strengths.map(|line| format!("-# {line}")));
    lines.push(String::new());
    if foe.log.is_empty() {
        lines.push(seat.said("rpg_fight_combat_start_log"));
    }
    let log = foe.log.iter().map(|entry| log_line(seat, entry, foe));
    lines.extend(log);
    if foe.is_charging {
        let told = seat.told("tower_combat_charging", &[("name", &foe.name)]);
        lines.push(format!("\n{} **{told}**", seat.icon("warning")));
    }
    lines
}

/// What makes this opponent more than its numbers.
fn strengths(seat: &Seat<'_>, foe: &Encounter) -> Vec<String> {
    let traits = foe.traits.iter().map(|one| seat.trait_line(*one));
    let mut lines: Vec<String> = traits.collect();
    lines.extend(foe.mechanic.map(|mechanic| seat.mechanic_line(mechanic)));
    if foe.shield > 0.0 {
        let told = seat.told("tower_combat_shield", &[("shield", &foe.shield)]);
        lines.push(format!("{} {told}", seat.icon("shield")));
    }
    if foe.minions > 0 {
        let told = seat.told("tower_combat_minions", &[("count", &foe.minions)]);
        lines.push(format!("{} {told}", seat.icon("rpgBoss")));
    }
    let is_rewarded = foe.bounty.unwrap_or(1.0) != 1.0;
    lines.extend(power_line(seat, foe.power.unwrap_or(1.0), is_rewarded));
    lines
}

/// A turn of the fight, in one line.
fn log_line(seat: &Seat<'_>, entry: &LogEntry, foe: &Encounter) -> String {
    let emoji = seat.foe_icon(&foe.emoji, foe.rank);
    let critical = |is_critical: bool| {
        if is_critical {
            seat.said("rpg_fight_critical_suffix")
        } else {
            String::new()
        }
    };
    // Every text about the opponent names it; `icon` is empty for those of the plain fights.
    let line = |icon: &str, text: &str, more: &[(&str, &dyn Display)]| {
        let names: [(&str, &dyn Display); 2] = [("emoji", &emoji), ("name", &foe.name)];
        let told = seat.told(text, &[names.as_slice(), more].concat());
        if icon.is_empty() {
            told
        } else {
            format!("{} {told}", seat.icon(icon))
        }
    };
    let bold = |icon: &str, text: &str| format!("{} **{}**", seat.icon(icon), line("", text, &[]));
    match entry {
        LogEntry::Attack {
            damage,
            is_critical,
        } => {
            let values: [(&str, &dyn Display); 2] =
                [("dmg", damage), ("crit", &critical(*is_critical))];
            line("", "rpg_fight_action_attack", &values)
        }
        LogEntry::Skill {
            name,
            emoji,
            damage,
            is_critical,
        } => seat.told(
            "rpg_fight_action_skill",
            &[
                ("emoji", emoji),
                ("skill", name),
                ("dmg", damage),
                ("crit", &critical(*is_critical)),
                ("name", &foe.name),
            ],
        ),
        LogEntry::Support { name, emoji } => seat.told(
            "rpg_fight_action_skill_support",
            &[("emoji", emoji), ("skill", name)],
        ),
        LogEntry::Defend { hp } => line("rpgDef", "tower_log_defend", &[("hp", hp)]),
        LogEntry::Potion { hp } => line("rpgPotion", "tower_log_potion", &[("hp", hp)]),
        LogEntry::Heal { hp } => line("rpgHp", "tower_log_heal", &[("hp", hp)]),
        LogEntry::Monster {
            damage,
            is_critical,
            is_heavy,
            is_parried,
        } => {
            let (icon, text) = match (is_parried, is_heavy) {
                (true, _) => ("rpgDef", "tower_log_parried"),
                (false, true) => ("rpgBoss", "tower_log_heavy"),
                (false, false) => ("", "rpg_fight_monster_turn_log"),
            };
            let values: [(&str, &dyn Display); 2] =
                [("dmg", damage), ("crit", &critical(*is_critical))];
            line(icon, text, &values)
        }
        LogEntry::Evaded => line("", "rpg_fight_monster_evaded", &[]),
        LogEntry::Dodged => line("rpgSpd", "tower_log_dodged", &[]),
        LogEntry::Charge => line("rpgBoss", "tower_log_charge", &[]),
        LogEntry::Enrage => line("rpgAtk", "tower_log_enrage", &[]),
        LogEntry::Thorns { damage } => line("", "rpg_fight_thorns_log", &[("dmg", damage)]),
        LogEntry::FoeDodged => line("rpgSpd", "tower_log_foe_dodged", &[]),
        LogEntry::Shield { damage } => line("shield", "tower_log_shield", &[("dmg", damage)]),
        LogEntry::ShieldBroken => bold("shield", "tower_log_shield_broken"),
        LogEntry::Summon { count } => line("rpgBoss", "tower_log_summon", &[("count", count)]),
        LogEntry::Dispel => line("rpgEnchant", "tower_log_dispel", &[]),
        LogEntry::Phase => bold("crown", "tower_log_phase"),
        LogEntry::Regen { hp } => line("rpgRest", "tower_log_regen", &[("hp", hp)]),
        LogEntry::Drain { hp } => line("rpgHp", "tower_log_drain", &[("hp", hp)]),
        LogEntry::Spikes { damage } => line("shield", "tower_log_spikes", &[("dmg", damage)]),
        LogEntry::LastStand => bold("star", "tower_log_last_stand"),
        LogEntry::Ally { damage } => line("rpgClan", "tower_log_ally", &[("dmg", damage)]),
    }
}

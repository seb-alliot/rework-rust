//! What a player enters the Tower with (`previewTowerEntry`).
use std::collections::BTreeMap;

use runique::prelude::{serde_json::Value, *};

use super::{Climbing, PlayedTower};
use crate::formulaires::towers::tower_settings::Upgrade as SoldUpgrade;
use base_writing::sent_values::number;
use entities_games::rpg_title;
use guild_progression::{players::Playing, worth::Belongings};
use guild_rpg::{
    fighters::{
        classes::{Class, Modifiers, Passive, class},
        combatant::Fights,
    },
    tower::numbers::{
        shards::{Upgrade, UpgradeBonus, UpgradeEffect, upgrade_bonus},
        skills::TowerSkill,
        stats::{Brought, CoreStats, FourStats, entry_stats},
    },
};

const COMPRESSED: &str = "COMPRESSED";
const RESET: &str = "RESET";
const POTIONS: i32 = 1;

pub struct Entry {
    /// `COMPRESSED` or `RESET`.
    pub mode: &'static str,
    pub stats: CoreStats,
    /// What the character is worth outside, to show what became of it.
    pub character: FourStats,
    /// The skills they may buy for a climb. A mask names them by their place.
    pub skills: Vec<TowerSkill>,
    pub potions: i32,
    pub gold: f64,
    pub fortune: f64,
    pub title: Option<String>,
    pub class: Option<&'static Class>,
}

/// The level bought of each upgrade, those taken off the shop included.
pub fn upgrade_levels(bought: &Value, upgrades: &[SoldUpgrade]) -> BTreeMap<String, i32> {
    let level = |upgrade: &SoldUpgrade| {
        let level = bought
            .get(&upgrade.id)
            .and_then(|level| number(Some(level)));
        let level = level.unwrap_or(0.0).trunc();
        level.clamp(0.0, f64::from(upgrade.max_level)) as i32
    };
    let levels = upgrades.iter();
    levels
        .map(|upgrade| (upgrade.id.clone(), level(upgrade)))
        .collect()
}

fn bonus_of(bought: &Value, upgrades: &[SoldUpgrade]) -> UpgradeBonus {
    let known: Vec<Upgrade<'_>> = upgrades
        .iter()
        .filter_map(|upgrade| {
            Some(Upgrade {
                id: &upgrade.id,
                effect: UpgradeEffect::of(upgrade.effect)?,
                per_level: upgrade.per_level,
            })
        })
        .collect();
    upgrade_bonus(&known, &upgrade_levels(bought, upgrades))
}

pub(super) async fn of(
    player: &impl Playing,
    tower: &PlayedTower,
    on_equal_terms: bool,
) -> Result<Entry, DbErr> {
    let (character, climber) = tokio::try_join!(player.player(), player.climber())?;
    let db = player.db();
    let characters = std::slice::from_ref(&character);
    let belongings = Belongings::of(db, player.settings(), characters).await?;
    let fighter = belongings.fighter_of(&character);
    let title = match character.active_title_id.as_deref() {
        Some(id) if !on_equal_terms => rpg_title::Entity::find_by_id(id).one(db).await?,
        _ => None,
    };
    let rules = tower.rules();
    let mode = if on_equal_terms || rules.entry_mode != COMPRESSED {
        RESET
    } else {
        COMPRESSED
    };
    let class = class(character.class_name.as_deref());
    let worth = fighter.statistics();
    let worth = FourStats {
        attack: worth.attack,
        defense: worth.defense,
        speed: worth.speed,
        max_health: worth.max_health,
    };
    let bonus = if on_equal_terms {
        UpgradeBonus::default()
    } else {
        bonus_of(&climber.upgrades, &rules.upgrades)
    };
    let mut brought = Brought {
        character: worth,
        character_cap: if mode == COMPRESSED {
            rules.inherit_cap_percent
        } else {
            0
        },
        upgrades: bonus.stats,
        upgrades_critical: bonus.critical,
        ..Brought::default()
    };
    if let Some(title) = &title {
        brought.title_cap = rules.title_cap_percent;
        brought.title_critical = f64::from(title.crit_bonus);
        brought.title = FourStats {
            attack: f64::from(title.attack_bonus),
            defense: f64::from(title.defense_bonus),
            speed: f64::from(title.speed_bonus),
            max_health: f64::from(title.health_bonus),
        };
    }
    let modifiers = class.map_or(Modifiers::NONE, |class| class.modifiers);
    let passive = class.map_or(Passive::NONE, |class| class.passive);
    let skills = fighter.skills().iter().filter(|_| !on_equal_terms);
    Ok(Entry {
        mode,
        stats: entry_stats(&modifiers, &passive, &brought),
        character: worth,
        skills: skills.map(TowerSkill::of).collect(),
        potions: POTIONS + bonus.potions,
        gold: bonus.gold,
        fortune: bonus.fortune,
        title: title.map(|title| title.name),
        class,
    })
}

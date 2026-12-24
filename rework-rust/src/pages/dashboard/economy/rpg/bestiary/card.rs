//! A creature as the bestiary lists it.
use runique::prelude::*;

use super::{Monster, title_name};
use crate::pages::dashboard::{
    economy::rpg::{Known, quests::points_label, titles::Title},
    shared::{
        discord_text::{Piece, pieces},
        translated_texts::{day, number, text, text_with},
    },
};

#[derive(Serialize)]
pub struct Card {
    emoji: Vec<Piece>,
    name: String,
    badges: Vec<Badge>,
    description: String,
    /// Its icon, and its value.
    stats: [(&'static str, String); 4],
    xp: String,
    coins: String,
    facts: Vec<Fact>,
    loot: Vec<Row>,
    is_on: bool,
    /// Turns it on or off, once `/on` or `/off` follows.
    switches: String,
    edit: String,
    edit_label: String,
    /// `None` for those every server has.
    delete: Option<Delete>,
}

#[derive(Serialize)]
struct Badge {
    label: String,
    tone: &'static str,
    hint: String,
}

/// What it gives besides, or what became of it.
#[derive(Default, Serialize)]
struct Fact {
    icon: &'static str,
    label: String,
    hint: String,
    /// The clans don't take it for now.
    is_dormant: bool,
}

#[derive(Serialize)]
struct Row {
    emoji: Vec<Piece>,
    name: String,
    chance: String,
}

#[derive(Serialize)]
struct Delete {
    address: String,
    label: String,
    icon: &'static str,
    question: String,
}

impl Card {
    /// `days`: how long its fights are counted for.
    pub(super) fn of(
        monster: &Monster,
        titles: &[Title],
        days: i64,
        address: &str,
        known: &Known,
    ) -> Self {
        let own = format!("{}/monsters/{}", known.home, monster.id);
        Self {
            emoji: pieces(&monster.emoji),
            name: monster.name.clone(),
            badges: badges(monster),
            description: monster.description.clone(),
            stats: [
                ("heart", number(monster.health)),
                ("zap", number(monster.attack)),
                ("shield", number(monster.defense)),
                ("activity", number(monster.speed)),
            ],
            xp: format!("{} +{}", text("eco_xp"), number(monster.xp_reward)),
            coins: format!("+{}", number(monster.coin_reward)),
            facts: facts(monster, titles, days, known),
            loot: monster
                .drops
                .iter()
                .map(|loot| Row {
                    emoji: pieces(&loot.emoji),
                    name: loot.item_name.clone(),
                    chance: match loot.coin_bonus {
                        0 => format!("{} %", loot.chance()),
                        bonus => format!("{} % +{}", loot.chance(), number(bonus)),
                    },
                })
                .collect(),
            is_on: monster.enabled,
            switches: own.clone(),
            edit: format!("{address}&edit={}", monster.id),
            edit_label: text(if monster.is_shipped() {
                "eco_bestiary_btn_customize"
            } else {
                "eco_btn_edit"
            }),
            delete: (!monster.is_shipped()).then(|| Delete::of(monster, &own)),
        }
    }
}

fn badges(monster: &Monster) -> Vec<Badge> {
    let badge = |name, tone| Badge {
        label: text(name),
        tone,
        hint: String::new(),
    };
    let mut badges = vec![Badge {
        label: format!("{} {}", text("eco_rpg_level"), monster.level),
        tone: "neutral",
        hint: String::new(),
    }];
    if monster.is_boss {
        badges.push(badge("eco_bestiary_badge_boss", "warning"));
    }
    badges.push(if monster.is_shipped() {
        badge("eco_bestiary_badge_default", "neutral")
    } else if monster.overrides_global {
        badge("eco_bestiary_badge_custom", "primary")
    } else {
        badge("eco_bestiary_badge_local", "success")
    });
    if !monster.enabled {
        badges.push(badge("eco_bestiary_badge_disabled", "danger"));
    }
    if monster.off_difficulty == Some(true) {
        badges.push(Badge {
            hint: text("eco_bestiary_badge_tuned_hint"),
            ..badge("eco_bestiary_badge_tuned", "neutral")
        });
    }
    badges
}

fn facts(monster: &Monster, titles: &[Title], days: i64, known: &Known) -> Vec<Fact> {
    let config = known.config;
    let mut facts = Vec::new();
    if let Some(hours) = monster.boss_respawn_hours.filter(|_| monster.is_boss) {
        facts.push(Fact {
            icon: "clock",
            label: text_with("eco_bestiary_respawn", &[("hours", &hours.to_string())]),
            ..Fact::default()
        });
    }
    let is_by_guilds = config.is_by_guilds();
    if monster.clan_points > 0 && config.has_teams(is_by_guilds) {
        facts.push(Fact {
            icon: "flag",
            label: points_label(monster.clan_points, is_by_guilds),
            is_dormant: !is_by_guilds && !config.clan_points_from_rpg,
            ..Fact::default()
        });
    }
    if let Some(title) = title_name(&monster.win_title_id, titles) {
        facts.push(Fact {
            icon: "crown",
            label: title.to_owned(),
            ..Fact::default()
        });
    }
    if let Some(first) = &monster.first_kill {
        facts.push(Fact {
            icon: "award",
            label: first.name().to_owned(),
            hint: text_with(
                "eco_bestiary_first_kill_hint",
                &[("date", &day(&first.at, &known.zone))],
            ),
            ..Fact::default()
        });
    } else if monster.has_first_kill_reward() {
        facts.push(Fact {
            icon: "award",
            label: text("eco_bestiary_first_kill_open"),
            ..Fact::default()
        });
    }
    if let Some(rate) = monster.battles.win_rate() {
        facts.push(Fact {
            icon: "swords",
            label: text_with(
                "eco_bestiary_winrate",
                &[
                    ("rate", &rate.to_string()),
                    ("battles", &number(monster.battles.battles)),
                ],
            ),
            hint: text_with("eco_bestiary_winrate_hint", &[("days", &days.to_string())]),
            ..Fact::default()
        });
    }
    facts
}

impl Delete {
    fn of(monster: &Monster, address: &str) -> Self {
        let (deed, label, icon, question) = if monster.overrides_global {
            (
                "restore",
                "eco_bestiary_btn_reset",
                "rotate-ccw",
                "eco_bestiary_reset_confirm",
            )
        } else {
            (
                "delete",
                "fb_delete",
                "trash-2",
                "eco_bestiary_delete_confirm",
            )
        };
        Self {
            address: format!("{address}/{deed}"),
            label: text(label),
            icon,
            question: text_with(question, &[("name", &monster.name)]),
        }
    }
}

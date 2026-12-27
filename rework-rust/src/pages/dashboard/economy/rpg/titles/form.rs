//! The form of a title.
use runique::prelude::*;

use super::Title;
use crate::{Known, kept::id_kept};
use tools::writing::translated_texts::text;

const USUAL_COLOR: &str = "#fbbf24";

/// The bot's own limits.
const MOST_STATS: i64 = 1000;
const MOST_HEALTH: i64 = 10_000;
const MOST_CRITICAL: i64 = 25;

#[derive(Serialize)]
pub(super) struct Form<'a> {
    title: String,
    saves: String,
    kept: String,
    name: &'a str,
    /// `{count} / 24…`: the page's script counts.
    name_hint: String,
    color: &'a str,
    description: &'a str,
    bonuses: Vec<Bonus>,
}

#[derive(Serialize)]
struct Bonus {
    name: &'static str,
    label: String,
    value: i64,
    max: i64,
}

impl<'a> Form<'a> {
    pub(super) fn of(edited: Option<&'a Title>, known: &Known) -> Self {
        let bonus = |name, label, read: fn(&Title) -> i64, max| Bonus {
            name,
            label: text(label),
            value: edited.map_or(0, read),
            max,
        };
        let mut critical = bonus(
            "critBonus",
            "eco_title_crit",
            |title| title.crit_bonus,
            MOST_CRITICAL,
        );
        critical.label.push_str(" (%)");
        Self {
            title: text(if edited.is_some() {
                "eco_title_modal_edit"
            } else {
                "eco_title_modal_create"
            }),
            saves: format!("{}/titles/save", known.home),
            kept: id_kept(edited.map(|title| title.id.as_str())),
            name: edited.map_or("", |title| &title.name),
            name_hint: text("eco_title_name_hint"),
            color: edited.map_or(USUAL_COLOR, |title| &title.color),
            description: edited.map_or("", |title| &title.description),
            bonuses: vec![
                bonus("attackBonus", "eco_atk", |t| t.attack_bonus, MOST_STATS),
                bonus("defenseBonus", "eco_def", |t| t.defense_bonus, MOST_STATS),
                bonus("speedBonus", "eco_spd", |t| t.speed_bonus, MOST_STATS),
                bonus(
                    "healthBonus",
                    "eco_bestiary_health",
                    |t| t.health_bonus,
                    MOST_HEALTH,
                ),
                critical,
            ],
        }
    }
}

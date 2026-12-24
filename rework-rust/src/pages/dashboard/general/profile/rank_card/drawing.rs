//! The card drawn, with its tiers and its badges.
use runique::{prelude::*, translation::current_lang};

use guild_core::user::rank_card::catalogue::{Achievement, Label, TIERS};

/// The gradient a badge of that tier is filled with.
#[derive(Serialize)]
pub struct Tier {
    name: &'static str,
    stops: Vec<Stop>,
}

#[derive(Serialize)]
struct Stop {
    offset: f64,
    color: &'static str,
}

#[derive(Serialize)]
pub(super) struct Badge {
    pub(super) id: &'static str,
    pub(super) label: &'static str,
    pub(super) description: &'static str,
    pub(super) drawing: Drawing,
    pub(super) is_earned: bool,
    /// Shown on the card.
    pub(super) is_picked: bool,
    /// How far the member is, or who gives it.
    pub(super) note: Option<String>,
}

/// A badge: its picture, or its path in the colors of its tier.
#[derive(Serialize)]
pub struct Drawing {
    image: Option<&'static str>,
    path: &'static str,
    tier: &'static str,
}

/// What the drawings of the badges are filled with.
pub fn tiers() -> Vec<Tier> {
    let tier = |&(name, colors): &(&'static str, &'static [&'static str])| Tier {
        name,
        stops: colors
            .iter()
            .copied()
            .enumerate()
            .map(|(at, color)| Stop {
                offset: at as f64 / (colors.len().max(2) - 1) as f64,
                color,
            })
            .collect(),
    };
    TIERS.iter().map(tier).collect()
}

pub fn label_text(label: &Label) -> &'static str {
    if current_lang().code() == "fr" {
        label.fr
    } else {
        label.en
    }
}

pub fn drawing(achievement: &Achievement) -> Drawing {
    Drawing {
        image: achievement.image,
        path: achievement.icon,
        tier: achievement.tier,
    }
}

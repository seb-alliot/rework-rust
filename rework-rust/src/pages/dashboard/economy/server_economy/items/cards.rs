//! An item in the list, with what it does.
use std::borrow::Cow;

use runique::prelude::*;

use super::{RARITIES, form::COMMON};
use crate::Known;
use dashboard_frame::economy::game_items::Item;
use tools::{
    discord::discord_text::{Piece, pieces},
    writing::translated_texts::{number, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Card<'a> {
    pub(super) name: &'a str,
    pub(super) emoji: Vec<Piece>,
    pub(super) kind: &'a str,
    pub(super) description: &'a str,
    marks: Vec<Mark<'a>>,
    /// The module that gives its reward is off: it isn't sold.
    is_locked: bool,
    pub(super) price: String,
    /// `None` for those every server has.
    own: Option<Own>,
}

#[derive(Serialize)]
struct Own {
    edit: String,
    delete: String,
}

#[derive(Serialize)]
struct Mark<'a> {
    icon: &'static str,
    label: Cow<'a, str>,
    tone: &'static str,
}

fn rarity_name(rarity: &str) -> Cow<'_, str> {
    RARITIES
        .iter()
        .find(|(id, _)| *id == rarity)
        .map_or(Cow::Borrowed(rarity), |(_, name)| text(name).into())
}

impl<'a> Card<'a> {
    pub(super) fn of(item: &'a Item, known: &Known) -> Self {
        let config = known.config;
        Self {
            name: &item.name,
            emoji: pieces(&item.emoji),
            kind: &item.kind,
            description: &item.description,
            marks: item_marks(item),
            is_locked: (item.level_xp_reward > 0 && !config.leveling_enabled)
                || (item.clan_points_reward > 0
                    && !(config.clans_enabled && config.clan_points_from_rpg))
                || (item.raid_assault_bonus > 0 && !config.raid_enabled),
            price: number(item.price),
            own: item
                .guild_id
                .as_ref()
                .filter(|_| known.may_manage)
                .map(|_| Own {
                    edit: known.listing(&format!("edit={}", item.id)),
                    delete: format!("{}/items/{}/delete", known.home, item.id),
                }),
        }
    }
}

fn item_marks<'a>(item: &'a Item) -> Vec<Mark<'a>> {
    let mut marks = Vec::new();
    let mut mark = |icon, label: Cow<'a, str>, tone| marks.push(Mark { icon, label, tone });
    let with = |name: &str, key: &str, value: i64| text_with(name, &[(key, &number(value))]);
    // Those of an accessory may take away.
    for (value, icon, name, tone) in [
        (item.atk_bonus, "zap", "ATK", "danger"),
        (item.def_bonus, "shield", "DEF", "primary"),
        (item.spd_bonus, "activity", "SPD", "warning"),
    ] {
        if value != 0 {
            mark(icon, format!("{name} {value:+}").into(), tone);
        }
    }
    if item.hp_bonus != 0 {
        let label = with("eco_item_hp_bonus_badge", "hp", item.hp_bonus);
        mark("heart", label.into(), "success");
    }
    if item.level_required > 0 {
        let label = with("eco_item_level_badge", "level", item.level_required);
        mark("", label.into(), "neutral");
    }
    if !matches!(item.rarity.as_str(), "" | COMMON) {
        mark("", rarity_name(&item.rarity), "primary");
    }
    if !item.purchasable {
        mark("", text("eco_item_not_sold_badge").into(), "neutral");
    }
    if item.hp_restore != 0 {
        mark(
            "heart",
            format!("HP {:+}", item.hp_restore).into(),
            "success",
        );
    }
    if item.energy_restore != 0 {
        let label = with("eco_item_energy_bonus_badge", "energy", item.energy_restore);
        mark("zap", label.into(), "warning");
    }
    if item.level_xp_reward != 0 {
        let label = format!("XP +{}", number(item.level_xp_reward));
        mark("star", label.into(), "primary");
    }
    if item.clan_points_reward != 0 {
        let label = with(
            "eco_item_clan_points_badge",
            "points",
            item.clan_points_reward,
        );
        mark("flag", label.into(), "primary");
    }
    if item.raid_assault_bonus != 0 {
        let label = with(
            "eco_item_raid_assaults_badge",
            "assaults",
            item.raid_assault_bonus,
        );
        mark("crown", label.into(), "warning");
    }
    marks
}

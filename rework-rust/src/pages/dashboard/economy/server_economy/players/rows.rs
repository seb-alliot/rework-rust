//! A player in the list, with what they wear and own.
use std::borrow::Cow;

use runique::prelude::*;

use super::bot_answers::{Held, Player, Worn};
use crate::Known;
use base_writing::sent_values::Filled;
use tools::{
    discord::discord_text::{Piece, pieces},
    forms::form_choices::Choice,
    writing::translated_texts::{number, text, text_with},
};

#[derive(Serialize)]
pub(super) struct Row<'a> {
    id: &'a str,
    rank: String,
    name: &'a str,
    avatar_url: Option<&'a str>,
    file: Option<String>,
    stats: [String; 3],
    balance: String,
    progress: String,
    gear: Vec<Gear<'a>>,
    bag: String,
    health: Gauge,
    energy: Gauge,
    /// Where they are, or where they go.
    place_label: String,
    place: Cow<'a, str>,
    is_traveling: bool,
    guild: Option<Gear<'a>>,
    edit: String,
    inventory: String,
}

/// Where the line of a player leads.
pub(super) struct Links {
    /// `None` for who can't see the members.
    pub(super) file: Option<String>,
    pub(super) edit: String,
    pub(super) inventory: String,
}

#[derive(Serialize)]
struct Gear<'a> {
    emoji: Vec<Piece>,
    label: Cow<'a, str>,
    /// Nothing is worn there.
    is_missing: bool,
}

#[derive(Serialize)]
struct Gauge {
    percent: i64,
    label: String,
}

#[derive(Serialize)]
pub(super) struct Edited {
    title: String,
    saves: String,
    figures: Vec<Figure>,
    closes_to: String,
}

#[derive(Serialize)]
struct Figure {
    id: String,
    name: &'static str,
    label: String,
    value: i64,
    min: i64,
}

#[derive(Serialize)]
pub(super) struct Bag<'a> {
    pub(super) title: String,
    /// Where an item given is sent.
    pub(super) gives: String,
    pub(super) items: Vec<Choice>,
    /// `None` when the bot doesn't answer.
    pub(super) held: Option<Vec<HeldRow<'a>>>,
    pub(super) closes_to: String,
}

#[derive(Serialize)]
pub(super) struct HeldRow<'a> {
    name: &'a str,
    emoji: Vec<Piece>,
    quantity: String,
    kind: &'a str,
    is_worn: bool,
    upgrade: Option<String>,
    removes: Removal,
    /// `None` for a single one.
    removes_all: Option<Removal>,
}

#[derive(Serialize)]
struct Removal {
    address: String,
    question: String,
}

impl Player {
    pub(super) fn row(&self, rank: usize, links: Links) -> Row<'_> {
        let mut gear = vec![
            Gear::worn(self.weapon.as_ref(), "⚔️", "eco_no_weapon", |weapon| {
                format!("{} (+{} ATK)", weapon.name, weapon.atk_bonus).into()
            }),
            Gear::worn(self.armor.as_ref(), "🛡️", "eco_no_armor", |armor| {
                format!("{} (+{} DEF)", armor.name, armor.def_bonus).into()
            }),
        ];
        gear.extend(self.accessories.iter().map(|accessory| {
            Gear::worn(Some(accessory), "💍", "", |accessory| {
                accessory.name.as_str().into()
            })
        }));
        Row {
            id: &self.user_id,
            rank: format!("#{rank}"),
            name: self.name(),
            avatar_url: self.avatar_url.as_deref(),
            file: links.file,
            stats: [
                format!("⚔️ {} ATK", number(self.attack)),
                format!("🛡️ {} DEF", number(self.defense)),
                format!("⚡ {} SPD", number(self.speed)),
            ],
            balance: number(self.balance),
            progress: text_with(
                "eco_player_level_xp",
                &[("level", &number(self.level)), ("xp", &number(self.xp))],
            ),
            gear,
            bag: text_with("eco_player_bag_size", &[("count", &number(self.bag_size))]),
            health: Gauge {
                percent: (self.health * 100 / self.max_health.max(1)).clamp(0, 100),
                label: format!("{} / {} HP", number(self.health), number(self.max_health)),
            },
            energy: Gauge {
                percent: self.energy.clamp(0, 100),
                label: format!("{}{}", self.energy, text("eco_energy_unit")),
            },
            place_label: text(if self.is_traveling {
                "eco_traveling_to"
            } else {
                "eco_location_at"
            }),
            place: self
                .travel_destination
                .as_deref()
                .map_or_else(|| text("eco_wild_lands").into(), Cow::Borrowed),
            is_traveling: self.is_traveling,
            guild: self.rpg_guild.as_ref().map(|guild| Gear {
                emoji: pieces(guild.emoji.as_deref().unwrap_or_default()),
                label: guild.name.as_str().into(),
                is_missing: false,
            }),
            edit: links.edit,
            inventory: links.inventory,
        }
    }

    pub(super) fn edited(&self, known: &Known, closes_to: String) -> Edited {
        let currency = [("currency", known.config.currency_name.as_str())];
        let figure = |name: &'static str, label: String, value, min| Figure {
            id: format!("player-{name}"),
            name,
            label,
            value,
            min,
        };
        Edited {
            title: text_with("eco_modal_edit_player", &[("name", self.name())]),
            saves: format!("{}/players/{}/save", known.home, self.user_id),
            figures: vec![
                figure(
                    "balance",
                    text_with("eco_balance_currency", &currency),
                    self.balance,
                    0,
                ),
                figure("level", text("eco_rpg_level"), self.level, 1),
                figure("xp", text("eco_xp"), self.xp, 0),
                figure("health", text("eco_hp"), self.health, 0),
                figure("energy", text("eco_energy_pct"), self.energy, 0),
                figure("attack", text("eco_atk"), self.attack, 0),
                figure("defense", text("eco_def"), self.defense, 0),
                figure("speed", text("eco_spd"), self.speed, 0),
                figure("maxHealth", text("eco_max_hp"), self.max_health, 1),
                figure("statPoints", text("eco_stat_points"), self.stat_points, 0),
                figure(
                    "skillPoints",
                    text("eco_skill_points"),
                    self.skill_points,
                    0,
                ),
            ],
            closes_to,
        }
    }
}

impl<'a> Gear<'a> {
    fn worn(
        worn: Option<&'a Worn>,
        usual: &str,
        missing: &str,
        label: impl Fn(&'a Worn) -> Cow<'a, str>,
    ) -> Self {
        match worn {
            Some(worn) => {
                let emoji = worn.emoji.filled();
                Self {
                    emoji: pieces(emoji.unwrap_or(usual)),
                    label: label(worn),
                    is_missing: false,
                }
            }
            None => Self {
                emoji: Vec::new(),
                label: text(missing).into(),
                is_missing: true,
            },
        }
    }
}

impl Held {
    pub(super) fn row(&self, home: &str, user_id: &str) -> HeldRow<'_> {
        let removal = |quantity: i64| {
            let mut question = text_with(
                "eco_inventory_remove_confirm",
                &[("quantity", &number(quantity)), ("item", &self.item.name)],
            );
            if self.equipped && quantity >= self.quantity {
                question = format!(
                    "{question}\n\n{}",
                    text("eco_inventory_remove_equipped_hint")
                );
            }
            Removal {
                address: format!(
                    "{home}/players/{user_id}/items/{}/take/{quantity}",
                    self.item_id
                ),
                question,
            }
        };
        HeldRow {
            name: &self.item.name,
            emoji: pieces(&self.item.emoji),
            quantity: format!("x{}", number(self.quantity)),
            kind: &self.item.kind,
            is_worn: self.equipped,
            upgrade: (self.upgrade > 0).then(|| format!("+{}", self.upgrade)),
            removes: removal(1),
            removes_all: (self.quantity > 1).then(|| removal(self.quantity)),
        }
    }
}

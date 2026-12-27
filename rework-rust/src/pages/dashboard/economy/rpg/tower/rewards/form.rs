//! The form of a reward.
use runique::prelude::*;

use super::{
    Delete,
    reward::{Kind, NAMES, Reward},
};
use crate::{
    Known,
    figures::{Figure, REWARD},
    kept::kept,
    prizes::{Offered, Prizes},
    tower::Read,
};
use tools::{
    forms::form_choices::SelectOption,
    writing::translated_texts::{text, text_with},
};

/// The bot's own limits.
const PRICE: (i64, i64) = (1, 1_000_000);

const FLOOR: (i64, i64) = (1, 1000);

const ENERGY: (i64, i64) = (0, 2_000_000);

const VOUCHERS: (i64, i64) = (0, 10);

const PURCHASES: (i64, i64) = (0, 10_000);

const STAT: (i64, i64) = (1, 100);

pub(super) const STATS: [(&str, &str); 6] = [
    ("POINTS", "eco_tower_stat_points"),
    ("ATTACK", "eco_tower_stat_attack"),
    ("DEFENSE", "eco_tower_stat_defense"),
    ("SPEED", "eco_tower_stat_speed"),
    ("HEALTH", "eco_tower_stat_health"),
    ("RANDOM", "eco_tower_stat_random"),
];

pub(super) const PERIODS: [(&str, &str); 3] = [
    ("NEVER", "eco_tower_limit_never"),
    ("DAILY", "eco_tower_limit_daily"),
    ("WEEKLY", "eco_tower_limit_weekly"),
];

#[derive(Serialize)]
pub(super) struct Form<'a> {
    title: String,
    icon: &'static str,
    saves: String,
    kept: String,
    name: &'a str,
    emoji: &'a str,
    description: &'a str,
    figures: Vec<Figure>,
    /// `None` for a floor, that is only won once.
    limit: Option<Limit>,
    prizes: Prizes<'a>,
    offered: Offered,
    points: [Figure; 1],
    stats: Vec<SelectOption>,
    has_stat: bool,
    amount: [Figure; 1],
    others: [Figure; 2],
    is_on: bool,
    delete: Option<Delete>,
    closes_to: String,
}

#[derive(Serialize)]
struct Limit {
    is_repeatable: bool,
    most: [Figure; 1],
    periods: Vec<SelectOption>,
}

/// What the form leaves out.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct KeptValues<'a> {
    kind: &'static str,
    stat_amount: i64,
    max_purchases: i64,
    limit_period: &'a str,
}

impl<'a> Form<'a> {
    pub(super) fn of(
        kind: Kind,
        edited: Option<&'a Reward>,
        read: &Read,
        address: String,
        known: &Known,
    ) -> Self {
        let fresh = Reward::new(kind);
        let reward = edited.unwrap_or(&fresh);
        let prize = edited.map(Reward::prize).unwrap_or_default();
        let others = KeptValues {
            kind: kind.id(),
            stat_amount: reward.stat_amount.max(STAT.0),
            max_purchases: reward.max_purchases,
            limit_period: &reward.limit_period,
        };
        Self {
            title: text(match (kind, edited.is_some()) {
                (Kind::Shop, true) => "eco_tower_modal_edit_shop",
                (Kind::Shop, false) => "eco_tower_modal_new_shop",
                (Kind::Milestone, true) => "eco_tower_modal_edit_milestone",
                (Kind::Milestone, false) => "eco_tower_modal_new_milestone",
            }),
            icon: kind.icon(),
            saves: format!("{}/tower-rewards/save", known.home),
            kept: kept(edited.map(|reward| reward.id.as_str()), others),
            name: edited.map_or("", |reward| &reward.name),
            emoji: edited.map_or("", |reward| &reward.emoji),
            description: edited.map_or("", |reward| &reward.description),
            figures: worth(kind, reward, &read.tower.settings.currency_name),
            limit: (kind == Kind::Shop).then(|| Limit::of(reward)),
            prizes: Prizes::of(&prize, &NAMES, text("eco_dungeon_rpg_xp"), known),
            offered: Offered::of(&[&prize], &read.items, &read.titles, &read.roles),
            points: [Figure::of(
                "clanPoints",
                "eco_tower_field_clan_points",
                reward.clan_points,
                REWARD,
            )
            .hinted("eco_tower_field_clan_points_hint")],
            has_stat: reward.stat.is_some(),
            stats: stats(reward.stat.as_deref()),
            amount: [Figure::of(
                "statAmount",
                "eco_tower_field_stat_amount",
                reward.stat_amount.max(STAT.0),
                STAT,
            )],
            others: [
                Figure::of(
                    "maxEnergy",
                    "eco_tower_field_max_energy",
                    reward.max_energy,
                    ENERGY,
                )
                .hinted("eco_tower_field_max_energy_hint"),
                Figure::of(
                    "reclassVouchers",
                    "eco_tower_field_reclass_vouchers",
                    reward.reclass_vouchers,
                    VOUCHERS,
                )
                .hinted("eco_tower_field_reclass_vouchers_hint"),
            ],
            is_on: reward.enabled,
            delete: edited.map(|reward| Delete::of(reward, known)),
            closes_to: address,
        }
    }
}

/// Its price, or its floor and the shards it gives.
fn worth(kind: Kind, reward: &Reward, currency: &str) -> Vec<Figure> {
    let named = |name| text_with(name, &[("currency", currency)]);
    match kind {
        Kind::Shop => vec![Figure::labelled(
            "price",
            named("eco_tower_field_price"),
            reward.price,
            PRICE,
        )],
        Kind::Milestone => vec![
            Figure::of("floor", "eco_tower_field_floor", reward.floor, FLOOR),
            Figure::labelled(
                "shards",
                named("eco_tower_field_bonus_shards"),
                reward.shards,
                REWARD,
            ),
        ],
    }
}

fn stats(picked: Option<&str>) -> Vec<SelectOption> {
    let none = SelectOption::of("", "eco_tower_stat_none", picked.is_none());
    let stats = STATS.into_iter();
    let stats = stats.map(|(id, name)| SelectOption::of(id, name, picked == Some(id)));
    std::iter::once(none).chain(stats).collect()
}

impl Delete {
    fn of(reward: &Reward, known: &Known) -> Self {
        Self {
            address: format!("{}/tower-rewards/{}/delete", known.home, reward.id),
            question: format!(
                "{}\n\n{}",
                text_with("eco_tower_reward_delete_confirm", &[("name", &reward.name)]),
                text("eco_tower_reward_delete_confirm_desc")
            ),
        }
    }
}

impl Limit {
    pub(super) fn of(reward: &Reward) -> Self {
        Self {
            is_repeatable: reward.repeatable,
            most: [Figure::of(
                "maxPurchases",
                "eco_tower_field_max_purchases",
                reward.max_purchases,
                PURCHASES,
            )
            .hinted("eco_tower_field_max_purchases_hint")],
            periods: PERIODS
                .into_iter()
                .map(|(id, name)| SelectOption::of(id, name, reward.limit_period == id))
                .collect(),
        }
    }
}

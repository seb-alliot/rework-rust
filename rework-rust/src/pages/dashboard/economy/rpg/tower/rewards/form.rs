//! The form of a reward.
use runique::prelude::{serde_json::json, *};

use super::{
    Delete,
    reward::{Kind, NAMES, Reward},
};
use crate::{
    Known,
    figures::{Figure, REWARD},
    prizes::{Offered, Prizes},
    titles::Title,
};
use pages_core::dashboard::shared::{
    forms::form_choices::{Choice, SelectOption},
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
pub(super) struct Form {
    title: String,
    icon: &'static str,
    saves: String,
    /// What the form leaves out.
    kept: String,
    pub(super) name: String,
    pub(super) emoji: String,
    description: String,
    /// Its price, or its floor and the shards it gives.
    figures: Vec<Figure>,
    /// `None` for a floor, that is only won once.
    limit: Option<Limit>,
    prizes: Prizes,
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

impl Form {
    pub(super) async fn of(
        kind: Kind,
        edited: Option<&Reward>,
        currency: &str,
        titles: &[Title],
        roles: Vec<Choice>,
        address: &str,
        known: &Known<'_>,
    ) -> Self {
        let reward = edited.cloned().unwrap_or_else(|| Reward::new(kind));
        let prize = reward.prize();
        let mut kept = json!({
            "kind": kind.id(),
            "statAmount": reward.stat_amount.max(STAT.0),
            "maxPurchases": reward.max_purchases,
            "limitPeriod": reward.limit_period,
        });
        if edited.is_some() {
            kept["id"] = json!(reward.id);
        }
        let named = |name| text_with(name, &[("currency", currency)]);
        let title = match (kind, edited.is_some()) {
            (Kind::Shop, true) => "eco_tower_modal_edit_shop",
            (Kind::Shop, false) => "eco_tower_modal_new_shop",
            (Kind::Milestone, true) => "eco_tower_modal_edit_milestone",
            (Kind::Milestone, false) => "eco_tower_modal_new_milestone",
        };
        let stat = reward.stat.as_deref();
        let mut stats = vec![SelectOption::of("", "eco_tower_stat_none", stat.is_none())];
        stats.extend(
            STATS
                .into_iter()
                .map(|(id, name)| SelectOption::of(id, name, stat == Some(id))),
        );
        Self {
            title: text(title),
            icon: kind.icon(),
            saves: format!("{}/tower-rewards/save", known.home),
            kept: kept.to_string(),
            figures: match kind {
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
            },
            limit: (kind == Kind::Shop).then(|| Limit::of(&reward)),
            prizes: Prizes::of(&prize, &NAMES, text("eco_dungeon_rpg_xp"), known),
            offered: Offered::of(&[&prize], titles, roles, known).await,
            points: [Figure::of(
                "clanPoints",
                "eco_tower_field_clan_points",
                reward.clan_points,
                REWARD,
            )
            .hinted("eco_tower_field_clan_points_hint")],
            has_stat: stat.is_some(),
            stats,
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
            delete: edited.map(|reward| Delete {
                address: format!("{}/tower-rewards/{}/delete", known.home, reward.id),
                question: format!(
                    "{}\n\n{}",
                    text_with("eco_tower_reward_delete_confirm", &[("name", &reward.name)],),
                    text("eco_tower_reward_delete_confirm_desc")
                ),
            }),
            closes_to: address.to_owned(),
            name: reward.name,
            emoji: reward.emoji,
            description: reward.description,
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

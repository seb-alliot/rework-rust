//! What the tower gives: the goods its shop sells, and what the players win the
//! first time they reach a floor.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    Tower,
    leaderboards::floor,
    navigation::{Links, reward_part, reward_parts},
};
use crate::pages::dashboard::{
    economy::rpg::{
        Known,
        figures::{Figure, REWARD},
        prizes::{Fact, Names, Offered, Prize, Prizes},
        titles::{self, Title},
    },
    shared::{
        discord_text::{Piece, pieces},
        form_choices::{self, Choice, SelectOption},
        translated_texts::{number, text, text_with},
    },
};

/// The values of `?part=`.
pub const SHOP: &str = "shop";
pub const MILESTONES: &str = "milestones";

/// The bot's own limits.
const PRICE: (i64, i64) = (1, 1_000_000);
const FLOOR: (i64, i64) = (1, 1000);
const ENERGY: (i64, i64) = (0, 2_000_000);
const VOUCHERS: (i64, i64) = (0, 10);
const PURCHASES: (i64, i64) = (0, 10_000);
const STAT: (i64, i64) = (1, 100);

/// What a point of vitality is worth.
const HEALTH_PER_POINT: i64 = 8;

const STATS: [(&str, &str); 6] = [
    ("POINTS", "eco_tower_stat_points"),
    ("ATTACK", "eco_tower_stat_attack"),
    ("DEFENSE", "eco_tower_stat_defense"),
    ("SPEED", "eco_tower_stat_speed"),
    ("HEALTH", "eco_tower_stat_health"),
    ("RANDOM", "eco_tower_stat_random"),
];
const PERIODS: [(&str, &str); 3] = [
    ("NEVER", "eco_tower_limit_never"),
    ("DAILY", "eco_tower_limit_daily"),
    ("WEEKLY", "eco_tower_limit_weekly"),
];

const NAMES: Names = Names {
    coins: "coins",
    xp: "xp",
    item: "itemName",
    title: "titleId",
    role: "roleId",
};

#[derive(Clone, Copy, PartialEq)]
pub enum Kind {
    Shop,
    Milestone,
}

#[derive(Clone, Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reward {
    id: String,
    pub kind: String,
    name: String,
    #[serde(default)]
    description: String,
    #[serde(default)]
    emoji: String,
    price: i64,
    floor: i64,
    repeatable: bool,
    title_id: Option<String>,
    role_id: Option<String>,
    coins: i64,
    xp: i64,
    clan_points: i64,
    item_name: Option<String>,
    shards: i64,
    stat: Option<String>,
    #[serde(default)]
    stat_amount: i64,
    #[serde(default)]
    max_energy: i64,
    #[serde(default)]
    reclass_vouchers: i64,
    /// `0`: as many as they like.
    #[serde(default)]
    max_purchases: i64,
    #[serde(default)]
    limit_period: String,
    enabled: bool,
}

#[derive(Serialize)]
pub struct Rewards {
    parts: Links,
    title: String,
    description: String,
    /// Under the list.
    note: String,
    empty: String,
    adds: String,
    adds_label: String,
    is_full: bool,
    most: String,
    currency_emoji: Vec<Piece>,
    rows: Vec<Row>,
    form: Option<Form>,
}

#[derive(Serialize)]
struct Row {
    emoji: Vec<Piece>,
    icon: &'static str,
    name: String,
    facts: Vec<Fact>,
    /// The price, or the floor.
    worth: String,
    is_price: bool,
    is_on: bool,
    /// Empty for who can't change it.
    edit: String,
    is_open: bool,
}

#[derive(Serialize)]
struct Form {
    title: String,
    icon: &'static str,
    saves: String,
    /// What the form leaves out.
    kept: String,
    name: String,
    emoji: String,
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

#[derive(Serialize)]
struct Delete {
    address: String,
    question: String,
}

impl Kind {
    /// As the bot names it.
    pub fn id(self) -> &'static str {
        match self {
            Self::Shop => "SHOP",
            Self::Milestone => "MILESTONE",
        }
    }

    fn part(self) -> &'static str {
        match self {
            Self::Shop => SHOP,
            Self::Milestone => MILESTONES,
        }
    }

    fn icon(self) -> &'static str {
        match self {
            Self::Shop => "shopping-cart",
            Self::Milestone => "bookmark",
        }
    }
}

impl Reward {
    fn new(kind: Kind) -> Self {
        Self {
            id: String::new(),
            kind: kind.id().to_owned(),
            name: String::new(),
            description: String::new(),
            emoji: String::new(),
            price: 100,
            floor: 10,
            repeatable: false,
            title_id: None,
            role_id: None,
            coins: 0,
            xp: 0,
            clan_points: 0,
            item_name: None,
            shards: 0,
            stat: None,
            stat_amount: 1,
            max_energy: 0,
            reclass_vouchers: 0,
            max_purchases: 0,
            limit_period: PERIODS[0].0.to_owned(),
            enabled: true,
        }
    }

    fn prize(&self) -> Prize {
        Prize {
            coins: self.coins,
            xp: self.xp,
            item: self.item_name.clone(),
            title: self.title_id.clone(),
            role: self.role_id.clone(),
        }
    }

    fn stat_label(&self) -> Option<String> {
        let stat = self.stat.as_deref()?;
        let (id, name) = STATS.into_iter().find(|(id, _)| *id == stat)?;
        let worth = if id == "HEALTH" { HEALTH_PER_POINT } else { 1 };
        let amount = number(self.stat_amount * worth);
        Some(match id {
            "POINTS" => text_with("eco_tower_reward_stat_points", &[("amount", &amount)]),
            "RANDOM" => text_with("eco_tower_reward_stat_random", &[("amount", &amount)]),
            _ => text_with(
                "eco_tower_reward_stat",
                &[("amount", &amount), ("stat", &text(name))],
            ),
        })
    }

    fn limit_label(&self) -> String {
        let name = match self.limit_period.as_str() {
            "DAILY" => "eco_tower_reward_max_purchases_daily",
            "WEEKLY" => "eco_tower_reward_max_purchases_weekly",
            _ => "eco_tower_reward_max_purchases",
        };
        text_with(name, &[("max", &number(self.max_purchases))])
    }

    fn facts(
        &self,
        currency: &str,
        titles: &[Title],
        roles: &[Choice],
        known: &Known,
    ) -> Vec<Fact> {
        let title = self.title_id.as_deref().filter(|id| !id.is_empty());
        let title = title.map(|id| {
            let saved = titles.iter().find(|title| title.id == id);
            saved.map_or(id, |title| title.name.as_str())
        });
        let xp = text("eco_dungeon_rpg_xp");
        let mut facts = self.prize().facts(&xp, title, roles, known);
        if self.clan_points > 0 {
            facts.push(Fact::of(
                "shield",
                text_with(
                    "eco_tower_reward_clan_points",
                    &[("amount", &number(self.clan_points))],
                ),
            ));
        }
        if let Some(label) = self.stat_label() {
            facts.push(Fact::of("arrow-up-right", label));
        }
        if self.max_energy > 0 {
            facts.push(Fact::of(
                "zap",
                text_with(
                    "eco_tower_reward_max_energy",
                    &[("amount", &number(self.max_energy))],
                ),
            ));
        }
        if self.reclass_vouchers > 0 {
            facts.push(Fact::of(
                "refresh-cw",
                text_with(
                    "eco_tower_reward_reclass_vouchers",
                    &[("count", &number(self.reclass_vouchers))],
                ),
            ));
        }
        if self.shards > 0 {
            facts.push(Fact::of(
                "diamond",
                format!("+{} {currency}", number(self.shards)),
            ));
        }
        if self.repeatable {
            facts.push(Fact::of("", text("eco_tower_reward_repeatable")));
        }
        if self.repeatable && self.max_purchases > 0 {
            facts.push(Fact::of("", self.limit_label()));
        }
        facts
    }
}

impl Rewards {
    pub async fn of(kind: Kind, tower: &Tower, known: &Known<'_>) -> Self {
        let (titles, roles) =
            tokio::join!(titles::saved(known.visit), form_choices::roles(known.visit));
        let roles = roles.unwrap_or_default();
        let address = reward_part(known.address, kind.part());
        let currency = &tower.settings.currency_name;
        let mut rewards: Vec<_> = tower
            .rewards
            .iter()
            .filter(|reward| reward.kind == kind.id())
            .collect();
        if kind == Kind::Milestone {
            // As a tower is read: its top first.
            rewards.sort_by_key(|reward| std::cmp::Reverse(reward.floor));
        }
        let most = tower.limits.rewards_max;
        let is_full = tower.rewards.len() >= most;
        let edited = known
            .asked
            .edit
            .as_deref()
            .and_then(|id| rewards.iter().find(|reward| reward.id == id).copied());
        let rows = rewards
            .iter()
            .map(|reward| Row {
                emoji: pieces(&reward.emoji),
                icon: kind.icon(),
                name: reward.name.clone(),
                facts: reward.facts(currency, &titles, &roles, known),
                worth: match kind {
                    Kind::Shop => number(reward.price),
                    Kind::Milestone => floor(reward.floor),
                },
                is_price: kind == Kind::Shop,
                is_on: reward.enabled,
                edit: if known.may_manage {
                    format!("{address}&edit={}", reward.id)
                } else {
                    String::new()
                },
                is_open: edited.is_some_and(|edited| edited.id == reward.id),
            })
            .collect();
        let is_written =
            known.may_manage && (edited.is_some() || (known.asked.new.is_some() && !is_full));
        let form = if is_written {
            Some(Form::of(kind, edited, currency, &titles, roles, &address, known).await)
        } else {
            None
        };
        let [title, description, note, empty, adds_label] = match kind {
            Kind::Shop => [
                "eco_tower_items_title",
                "eco_tower_items_desc",
                "eco_tower_rewards_desc",
                "eco_tower_shop_empty",
                "eco_tower_new_shop_btn",
            ],
            Kind::Milestone => [
                "eco_tower_milestones_title",
                "eco_tower_guide_milestones",
                "",
                "eco_tower_milestones_empty",
                "eco_tower_new_milestone_btn",
            ],
        };
        Self {
            parts: reward_parts(kind.part(), tower, known.address),
            title: text(title),
            description: text(description),
            note: if note.is_empty() {
                String::new()
            } else {
                text(note)
            },
            empty: text(empty),
            adds: format!("{address}&new=1"),
            adds_label: text(adds_label),
            is_full,
            most: text_with(
                "eco_tower_rewards_reason_limit",
                &[("max", &most.to_string())],
            ),
            currency_emoji: pieces(&tower.settings.currency_emoji),
            rows,
            form,
        }
    }
}

impl Form {
    async fn of(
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
    fn of(reward: &Reward) -> Self {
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

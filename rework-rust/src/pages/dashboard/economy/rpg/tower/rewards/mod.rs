//! What the tower gives: the goods its shop sells, and what the players win the
//! first time they reach a floor.
mod form;
mod reward;

use runique::prelude::*;

use super::{
    Read, Tower,
    leaderboards::floor,
    navigation::{Links, reward_part, reward_parts},
};
use crate::{
    Known,
    prizes::{Fact, names_of},
    titles,
};
use form::Form;
use tools::{
    discord::discord_text::{Piece, pieces},
    writing::translated_texts::{number, text, text_with},
};

pub use reward::{Kind, Reward};

/// The values of `?part=`.
pub const SHOP: &str = "shop";

pub const MILESTONES: &str = "milestones";

#[derive(Serialize)]
pub struct Rewards<'a> {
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
    rows: Vec<Row<'a>>,
    form: Option<Form<'a>>,
}

#[derive(Serialize)]
struct Row<'a> {
    emoji: Vec<Piece>,
    icon: &'static str,
    name: &'a str,
    facts: Vec<Fact<'a>>,
    /// The price, or the floor.
    worth: String,
    is_price: bool,
    is_on: bool,
    /// Empty for who can't change it.
    edit: String,
    is_open: bool,
}

#[derive(Serialize)]
struct Delete {
    address: String,
    question: String,
}

impl Kind {
    /// Its title, what it is, what is said under the list, what is said without any, and
    /// the button that adds one.
    fn texts(self) -> [String; 5] {
        let names = match self {
            Self::Shop => [
                "eco_tower_items_title",
                "eco_tower_items_desc",
                "eco_tower_rewards_desc",
                "eco_tower_shop_empty",
                "eco_tower_new_shop_btn",
            ],
            Self::Milestone => [
                "eco_tower_milestones_title",
                "eco_tower_guide_milestones",
                "",
                "eco_tower_milestones_empty",
                "eco_tower_new_milestone_btn",
            ],
        };
        names.map(|name| {
            if name.is_empty() {
                String::new()
            } else {
                text(name)
            }
        })
    }

    /// Those of `tower` of this kind, as they are listed.
    fn of_tower(self, tower: &Tower) -> Vec<&Reward> {
        let rewards = tower.rewards.iter();
        let mut rewards: Vec<_> = rewards.filter(|reward| reward.kind == self.id()).collect();
        if self == Self::Milestone {
            // As a tower is read: its top first.
            rewards.sort_by_key(|reward| std::cmp::Reverse(reward.floor));
        }
        rewards
    }
}

impl<'a> Rewards<'a> {
    pub fn of(kind: Kind, read: &'a Read, known: &Known) -> Self {
        let tower = &read.tower;
        let address = reward_part(known.address, kind.part());
        let rewards = kind.of_tower(tower);
        let most = tower.limits.rewards_max;
        let is_full = tower.rewards.len() >= most;
        let asked = known.asked;
        let edited = asked
            .edit
            .as_deref()
            .and_then(|id| rewards.iter().find(|reward| reward.id == id).copied());
        let is_written =
            known.may_manage && (edited.is_some() || (asked.new.is_some() && !is_full));
        let [title, description, note, empty, adds_label] = kind.texts();
        Self {
            parts: reward_parts(kind.part(), tower, known.address),
            title,
            description,
            note,
            empty,
            adds: format!("{address}&new=1"),
            adds_label,
            is_full,
            most: text_with(
                "eco_tower_rewards_reason_limit",
                &[("max", &most.to_string())],
            ),
            currency_emoji: pieces(&tower.settings.currency_emoji),
            rows: rows(kind, &rewards, edited, read, &address, known),
            form: is_written.then(|| Form::of(kind, edited, read, address, known)),
        }
    }
}

fn rows<'a>(
    kind: Kind,
    rewards: &[&'a Reward],
    edited: Option<&Reward>,
    read: &'a Read,
    address: &str,
    known: &Known,
) -> Vec<Row<'a>> {
    let currency = &read.tower.settings.currency_name;
    let titles = titles::by_id(&read.titles);
    let roles = names_of(&read.roles);
    rewards
        .iter()
        .map(|reward| Row {
            emoji: pieces(&reward.emoji),
            icon: kind.icon(),
            name: &reward.name,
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
        .collect()
}

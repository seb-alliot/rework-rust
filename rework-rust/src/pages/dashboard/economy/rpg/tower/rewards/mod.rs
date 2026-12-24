//! What the tower gives: the goods its shop sells, and what the players win the
//! first time they reach a floor.
mod form;
mod reward;

use runique::prelude::*;

use super::{
    Tower,
    leaderboards::floor,
    navigation::{Links, reward_part, reward_parts},
};
use crate::{Known, prizes::Fact, titles};
use form::Form;
use pages_core::dashboard::shared::{
    discord::discord_text::{Piece, pieces},
    forms::form_choices,
    writing::translated_texts::{number, text, text_with},
};

pub use reward::{Kind, Reward};

/// The values of `?part=`.
pub const SHOP: &str = "shop";

pub const MILESTONES: &str = "milestones";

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
struct Delete {
    address: String,
    question: String,
}

impl Rewards {
    pub async fn of(kind: Kind, tower: &Tower, known: &Known<'_>) -> Self {
        let (titles, roles) = tokio::join!(
            titles::saved_titles(known.visit),
            form_choices::roles(known.visit)
        );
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

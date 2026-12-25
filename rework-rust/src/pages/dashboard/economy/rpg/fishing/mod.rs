//! What bites, and what a filled fishing book gives. A server changes the species
//! every server has by making its own version of them.
mod bot_answers;
mod forms;

use runique::prelude::*;

use super::{Known, prizes::Fact};
use crate::deletion::Deletion;
use bot_answers::{Answer, Fish, Reward};
use dashboard_frame::visit::server_choices;
use forms::Form;
use guild_economy as economy;
use tools::{
    answers::route_answers::read_answer,
    discord::discord_text::{Piece, pieces},
    forms::form_choices::Choice,
    writing::translated_texts::{decimal, number, text, text_with},
};

/// From the most common, with their texts.
const RARITIES: [(&str, &str); 5] = [
    ("COMMON", "eco_fish_rarity_common"),
    ("UNCOMMON", "eco_fish_rarity_uncommon"),
    ("RARE", "eco_fish_rarity_rare"),
    ("EPIC", "eco_fish_rarity_epic"),
    ("LEGENDARY", "eco_fish_rarity_legendary"),
];

#[derive(Serialize)]
pub struct FishingTab {
    groups: Vec<Group>,
    rewards: Vec<Series>,
    form: Option<Form>,
}

#[derive(Serialize)]
struct Group {
    id: &'static str,
    name: String,
    chance: String,
    fish: Vec<Card>,
}

#[derive(Serialize)]
struct Card {
    emoji: Vec<Piece>,
    name: String,
    origin: String,
    facts: [String; 3],
    is_on: bool,
    /// Turns it on or off, once `/on` or `/off` follows.
    switches: String,
    edit: String,
    edit_label: String,
    /// `None` for those every server has.
    delete: Option<Deletion>,
}

#[derive(Serialize)]
struct Series {
    id: String,
    name: String,
    is_custom: bool,
    facts: Vec<Fact>,
    edit: String,
    resets: String,
}

impl FishingTab {
    pub async fn of(known: &Known<'_>) -> Option<Self> {
        let (answer, roles) = tokio::join!(
            read_answer::<Answer>(economy::fishing::fish::read(
                known.visit.engine(),
                known.visit.member.clone()
            )),
            server_choices::roles(known.visit),
        );
        let answer = answer?;
        let roles = roles.unwrap_or_default();
        Some(Self {
            groups: groups(&answer, known),
            rewards: answer
                .rewards
                .iter()
                .map(|reward| Series::of(reward, &roles, known))
                .collect(),
            form: Form::asked(&answer, roles, known).await,
        })
    }
}

/// The species by rarity, and how often each rarity bites.
fn groups(answer: &Answer, known: &Known) -> Vec<Group> {
    let weight = |rarity: &str| {
        let bites = |fish: &Fish| fish.rarity == rarity && fish.enabled;
        let weight = answer.rarity_weights.get(rarity).copied();
        weight
            .filter(|_| answer.species.iter().any(bites))
            .unwrap_or_default()
    };
    let total: f64 = RARITIES.into_iter().map(|(id, _)| weight(id)).sum();
    RARITIES
        .into_iter()
        .map(|(id, name)| {
            let chance = if total > 0.0 {
                weight(id) / total * 100.0
            } else {
                0.0
            };
            let digits = if chance < 10.0 { 1 } else { 0 };
            Group {
                id,
                name: text(name),
                chance: text_with(
                    "eco_fish_rarity_chance",
                    &[("chance", &decimal(chance, digits))],
                ),
                fish: answer
                    .species
                    .iter()
                    .filter(|fish| fish.rarity == id)
                    .map(|fish| Card::of(fish, known))
                    .collect(),
            }
        })
        .collect()
}

impl Card {
    fn of(fish: &Fish, known: &Known) -> Self {
        let key = urlencoding::encode(&fish.key);
        let address = format!("{}/fish/{key}", known.home);
        let coins = format!("+{} {}", number(fish.value), known.config.currency_name);
        Self {
            emoji: pieces(&fish.emoji),
            name: fish.name.clone(),
            origin: text(fish.origin()),
            facts: [
                coins.trim().to_owned(),
                format!("+{} XP", number(fish.xp)),
                text_with("eco_fish_caught", &[("count", &number(fish.caught))]),
            ],
            is_on: fish.enabled,
            switches: address.clone(),
            edit: format!("{}?edit={key}", known.address),
            edit_label: text(if fish.is_shipped() {
                "eco_fish_customize_btn"
            } else {
                "eco_btn_edit"
            }),
            delete: (!fish.is_shipped()).then(|| deletion(fish, &address)),
        }
    }
}

fn deletion(fish: &Fish, address: &str) -> Deletion {
    let address = format!("{address}/delete");
    if fish.overrides_default {
        Deletion::restoring(address, "eco_fish")
    } else {
        let question = text_with("eco_fish_delete_confirm", &[("name", &fish.name)]);
        Deletion::of(address, "eco_fish", question)
    }
}

impl Series {
    fn of(reward: &Reward, roles: &[Choice], known: &Known) -> Self {
        let title = reward.title_name.as_deref();
        let mut facts = reward.prize().facts("XP", title, roles, known);
        if reward.clan_points > 0 {
            let points = format!("+{}", number(reward.clan_points));
            facts.push(Fact::of("shield", points));
        }
        Self {
            id: reward.tier.clone(),
            name: reward.name(),
            is_custom: reward.custom,
            facts,
            edit: format!("{}?reward={}", known.address, reward.tier),
            resets: format!("{}/fish-rewards/{}/reset", known.home, reward.tier),
        }
    }
}

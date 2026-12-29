//! What bites, and what a filled fishing book gives. A server changes the species
//! every server has by making its own version of them.
mod bot_answers;
mod forms;

use runique::prelude::*;

use super::{
    Asked, Known,
    prizes::{Fact, RoleNames, names_of, only_if, saved_items},
    titles::{Title, saved_titles},
};
use crate::deletion::Deletion;
use bot_answers::{Answer, Fish, Reward};
use dashboard_frame::{
    economy::game_items::Item,
    visit::{member_visit::Visit, server_choices},
};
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
pub struct FishingTab<'a> {
    groups: Vec<Group<'a>>,
    rewards: Vec<Series<'a>>,
    form: Option<Form<'a>>,
}

#[derive(Serialize)]
struct Group<'a> {
    id: &'static str,
    name: String,
    chance: String,
    fish: Vec<Card<'a>>,
}

#[derive(Serialize)]
struct Card<'a> {
    emoji: Vec<Piece>,
    name: &'a str,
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
struct Series<'a> {
    id: &'a str,
    name: String,
    is_custom: bool,
    facts: Vec<Fact<'a>>,
    edit: String,
    resets: String,
}

/// What this tab reads.
pub struct Read {
    answer: Answer,
    roles: Vec<Choice>,
    /// The next two for the form of a reward only.
    items: Vec<Item>,
    titles: Vec<Title>,
}

impl Read {
    pub async fn of(visit: &Visit, asked: &Asked) -> Option<Self> {
        let is_giving = asked.reward.is_some();
        let (answer, roles, items, titles) = tokio::join!(
            read_answer(economy::fishing::fish::read(
                visit.engine(),
                visit.member.clone()
            )),
            server_choices::roles(visit),
            only_if(is_giving, saved_items(visit)),
            only_if(is_giving, saved_titles(visit)),
        );
        Some(Self {
            answer: answer?,
            roles: roles.unwrap_or_default(),
            items,
            titles,
        })
    }
}

impl<'a> FishingTab<'a> {
    pub fn of(read: &'a Read, known: &Known) -> Self {
        let roles = names_of(&read.roles);
        Self {
            groups: groups(&read.answer, known),
            rewards: read
                .answer
                .rewards
                .iter()
                .map(|reward| Series::of(reward, &roles, known))
                .collect(),
            form: Form::asked(read, known),
        }
    }
}

/// The species by rarity, and how often each rarity bites.
fn groups<'a>(answer: &'a Answer, known: &Known) -> Vec<Group<'a>> {
    let weight = |rarity: &str| {
        let bites = |fish: &Fish| fish.rarity == rarity && fish.enabled;
        let weight = answer.rarity_weights.get(rarity).copied();
        weight
            .filter(|_| answer.species.iter().any(bites))
            .unwrap_or_default()
    };
    let weights = RARITIES.map(|(id, _)| weight(id));
    let total: f64 = weights.iter().sum();
    RARITIES
        .into_iter()
        .zip(weights)
        .map(|((id, name), weight)| {
            let chance = if total > 0.0 {
                weight / total * 100.0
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

impl<'a> Card<'a> {
    fn of(fish: &'a Fish, known: &Known) -> Self {
        let key = runique::urlencoding::encode(&fish.key);
        let address = format!("{}/fish/{key}", known.home);
        let coins = format!("+{} {}", number(fish.value), known.config.currency_name);
        Self {
            emoji: pieces(&fish.emoji),
            name: &fish.name,
            origin: text(fish.origin()),
            facts: [
                coins.trim().to_owned(),
                format!("+{} XP", number(fish.xp)),
                text_with("eco_fish_caught", &[("count", &number(fish.caught))]),
            ],
            is_on: fish.enabled,
            edit: format!("{}?edit={key}", known.address),
            edit_label: text(if fish.is_shipped() {
                "eco_fish_customize_btn"
            } else {
                "eco_btn_edit"
            }),
            delete: (!fish.is_shipped()).then(|| deletion(fish, &address)),
            switches: address,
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

impl<'a> Series<'a> {
    fn of(reward: &'a Reward, roles: &RoleNames<'a>, known: &Known) -> Self {
        let title = reward.title_name.as_deref();
        let mut facts = reward.prize().facts("XP", title, roles, known);
        if reward.clan_points > 0 {
            let points = format!("+{}", number(reward.clan_points));
            facts.push(Fact::of("shield", points));
        }
        Self {
            id: &reward.tier,
            name: reward.name(),
            is_custom: reward.custom,
            facts,
            edit: format!("{}?reward={}", known.address, reward.tier),
            resets: format!("{}/fish-rewards/{}/reset", known.home, reward.tier),
        }
    }
}

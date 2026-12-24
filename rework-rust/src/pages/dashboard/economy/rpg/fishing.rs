//! What bites, and what a filled fishing book gives. A server changes the species
//! every server has by making its own version of them.
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    Known,
    figures::Figure,
    prizes::{Fact, Names, Offered, Prize, Prizes},
    titles,
};
use crate::guild::economy;
use crate::pages::dashboard::shared::route_answers::read_answer;
use crate::pages::dashboard::shared::{
    discord_text::{Piece, pieces},
    emojis::Emojis,
    form_choices::{self, Choice, SelectOption},
    translated_texts::{decimal, number, text, text_with},
};

/// From the most common, with their texts.
const RARITIES: [(&str, &str); 5] = [
    ("COMMON", "eco_fish_rarity_common"),
    ("UNCOMMON", "eco_fish_rarity_uncommon"),
    ("RARE", "eco_fish_rarity_rare"),
    ("EPIC", "eco_fish_rarity_epic"),
    ("LEGENDARY", "eco_fish_rarity_legendary"),
];
const SHIPPED: &str = "DEFAULT";

/// The bot's own limits.
const VALUE: (i64, i64) = (0, 100_000);
const XP: (i64, i64) = (0, 10_000);
const POINTS: (i64, i64) = (0, 100_000);

const REWARD: Names = Names {
    coins: "coinReward",
    xp: "xpReward",
    item: "itemName",
    title: "titleId",
    role: "roleId",
};

/// `/economy/fish`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    species: Vec<Fish>,
    rewards: Vec<Reward>,
    rarity_weights: HashMap<String, f64>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Fish {
    /// What its addresses hold.
    key: String,
    name: String,
    emoji: String,
    rarity: String,
    value: i64,
    xp: i64,
    enabled: bool,
    scope: String,
    overrides_default: bool,
    caught: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Reward {
    /// A rarity, or `COMPLETE` for the whole book.
    tier: String,
    coin_reward: i64,
    xp_reward: i64,
    clan_points: i64,
    item_name: Option<String>,
    role_id: Option<String>,
    title_id: Option<String>,
    title_name: Option<String>,
    /// Whether the server chose it.
    custom: bool,
}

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
    delete: Option<Delete>,
}

#[derive(Serialize)]
struct Delete {
    address: String,
    label: String,
    icon: &'static str,
    question: String,
    confirm_label: String,
    tone: &'static str,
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

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Form {
    Fish(FishForm),
    Reward(RewardForm),
}

#[derive(Serialize)]
struct FishForm {
    title: String,
    saves: String,
    kept: String,
    name: String,
    /// It is what finds the original again.
    is_name_locked: bool,
    name_hint: String,
    emoji: String,
    rarities: Vec<SelectOption>,
    figures: [Figure; 2],
    is_on: bool,
    emojis: Emojis,
}

#[derive(Serialize)]
struct RewardForm {
    title: String,
    saves: String,
    prizes: Prizes,
    points: [Figure; 1],
    offered: Offered,
}

impl FishingTab {
    pub async fn of(known: &Known<'_>) -> Option<Self> {
        let (answer, roles) = tokio::join!(
            read_answer::<Answer>(economy::fish::read(
                known.visit.engine(),
                known.visit.member.clone()
            )),
            form_choices::roles(known.visit),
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

impl Fish {
    fn is_shipped(&self) -> bool {
        self.scope == SHIPPED
    }

    fn origin(&self) -> &'static str {
        match (self.is_shipped(), self.overrides_default) {
            (true, _) => "eco_fish_scope_default",
            (false, true) => "eco_fish_scope_override",
            (false, false) => "eco_fish_scope_guild",
        }
    }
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
            delete: (!fish.is_shipped()).then(|| Delete::of(fish, &address)),
        }
    }
}

impl Delete {
    fn of(fish: &Fish, address: &str) -> Self {
        let address = format!("{address}/delete");
        if fish.overrides_default {
            Self {
                address,
                label: text("eco_fish_restore_btn"),
                icon: "rotate-ccw",
                question: format!(
                    "{}\n\n{}",
                    text("eco_fish_restore_confirm"),
                    text("eco_fish_restore_confirm_desc")
                ),
                confirm_label: text("eco_fish_restore_btn"),
                tone: "warning",
            }
        } else {
            Self {
                address,
                label: text("eco_fish_delete_btn"),
                icon: "trash-2",
                question: text_with("eco_fish_delete_confirm", &[("name", &fish.name)]),
                confirm_label: text("common_delete"),
                tone: "danger",
            }
        }
    }
}

impl Reward {
    fn name(&self) -> String {
        match RARITIES.iter().find(|(id, _)| *id == self.tier) {
            Some((_, name)) => text_with("eco_fish_tier_rarity", &[("rarity", &text(name))]),
            None => text("eco_fish_tier_complete"),
        }
    }

    fn prize(&self) -> Prize {
        Prize {
            coins: self.coin_reward,
            xp: self.xp_reward,
            item: self.item_name.clone(),
            title: self.title_id.clone(),
            role: self.role_id.clone(),
        }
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

impl Form {
    /// The one the address asks for.
    async fn asked(answer: &Answer, roles: Vec<Choice>, known: &Known<'_>) -> Option<Self> {
        if !known.may_manage {
            return None;
        }
        let asked = known.asked;
        let reward = asked.reward.as_deref();
        if let Some(reward) =
            reward.and_then(|tier| answer.rewards.iter().find(|reward| reward.tier == tier))
        {
            return Some(Self::Reward(RewardForm::of(reward, roles, known).await));
        }
        let edited = asked
            .edit
            .as_deref()
            .and_then(|key| answer.species.iter().find(|fish| fish.key == key));
        (edited.is_some() || asked.new.is_some()).then(|| Self::Fish(FishForm::of(edited, known)))
    }
}

impl FishForm {
    fn of(edited: Option<&Fish>, known: &Known) -> Self {
        let is_name_locked = edited.is_some_and(|fish| fish.is_shipped() || fish.overrides_default);
        let rarity = edited.map_or(RARITIES[0].0, |fish| fish.rarity.as_str());
        let currency = &known.config.currency_name;
        let mut value = Figure::of(
            "value",
            "eco_fish_field_value",
            edited.map_or(10, |fish| fish.value),
            VALUE,
        );
        if !currency.is_empty() {
            value.label.clone_from(currency);
        }
        Self {
            title: text(if edited.is_some() {
                "eco_fish_modal_edit"
            } else {
                "eco_fish_modal_new"
            }),
            saves: format!("{}/fish/save", known.home),
            // The field is off when it is locked, and isn't sent.
            kept: edited
                .map_or_else(
                    || json!({}),
                    |fish| json!({ "key": fish.key, "name": fish.name }),
                )
                .to_string(),
            name: edited.map(|fish| fish.name.clone()).unwrap_or_default(),
            is_name_locked,
            name_hint: match (is_name_locked, edited) {
                (true, _) => text("eco_fish_name_locked_hint"),
                (false, Some(_)) => text("eco_fish_rename_hint"),
                (false, None) => String::new(),
            },
            emoji: edited.map_or_else(|| "🐟".to_owned(), |fish| fish.emoji.clone()),
            rarities: RARITIES
                .into_iter()
                .map(|(id, name)| SelectOption::of(id, name, id == rarity))
                .collect(),
            figures: [
                value,
                Figure::labelled("xp", "XP".to_owned(), edited.map_or(5, |fish| fish.xp), XP),
            ],
            is_on: edited.is_none_or(|fish| fish.enabled),
            emojis: Emojis::of(known.visit.guild_id()),
        }
    }
}

impl RewardForm {
    async fn of(reward: &Reward, roles: Vec<Choice>, known: &Known<'_>) -> Self {
        let prize = reward.prize();
        let titles = titles::saved(known.visit).await;
        Self {
            title: reward.name(),
            saves: format!("{}/fish-rewards/{}/save", known.home, reward.tier),
            prizes: Prizes::of(&prize, &REWARD, "XP".to_owned(), known),
            points: [Figure::of(
                "clanPoints",
                "eco_fish_reward_clan_points",
                reward.clan_points,
                POINTS,
            )
            .hinted("eco_fish_reward_clan_points_hint")],
            offered: Offered::of(&[&prize], &titles, roles, known).await,
        }
    }
}

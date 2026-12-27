//! The forms of a species and of a reward.
use runique::prelude::*;

use super::{
    RARITIES, Read,
    bot_answers::{Fish, Reward},
};
use crate::{
    Known,
    figures::Figure,
    kept::written,
    prizes::{Names, Offered, Prizes},
};
use tools::{
    discord::emojis::Emojis, forms::form_choices::SelectOption, writing::translated_texts::text,
};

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

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
pub(super) enum Form<'a> {
    Fish(FishForm<'a>),
    Reward(RewardForm<'a>),
}

#[derive(Serialize)]
pub(super) struct FishForm<'a> {
    title: String,
    saves: String,
    kept: String,
    pub(super) name: &'a str,
    /// It is what finds the original again.
    is_name_locked: bool,
    name_hint: String,
    pub(super) emoji: &'a str,
    rarities: Vec<SelectOption>,
    figures: [Figure; 2],
    is_on: bool,
    emojis: Emojis,
}

#[derive(Serialize)]
pub(super) struct RewardForm<'a> {
    title: String,
    saves: String,
    prizes: Prizes<'a>,
    points: [Figure; 1],
    offered: Offered,
}

/// What the address of a species is made of: nothing for a new one. The field of the name
/// is off when it is locked, and isn't sent.
#[derive(Serialize)]
struct KeptValues<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    key: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    name: Option<&'a str>,
}

impl<'a> Form<'a> {
    /// The one the address asks for.
    pub(super) fn asked(read: &'a Read, known: &Known) -> Option<Self> {
        if !known.may_manage {
            return None;
        }
        let asked = known.asked;
        let answer = &read.answer;
        let reward = asked.reward.as_deref();
        if let Some(reward) =
            reward.and_then(|tier| answer.rewards.iter().find(|reward| reward.tier == tier))
        {
            return Some(Self::Reward(RewardForm::of(reward, read, known)));
        }
        let edited = asked
            .edit
            .as_deref()
            .and_then(|key| answer.species.iter().find(|fish| fish.key == key));
        (edited.is_some() || asked.new.is_some()).then(|| Self::Fish(FishForm::of(edited, known)))
    }
}

impl<'a> FishForm<'a> {
    pub(super) fn of(edited: Option<&'a Fish>, known: &Known) -> Self {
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
            kept: written(&KeptValues {
                key: edited.map(|fish| fish.key.as_str()),
                name: edited.map(|fish| fish.name.as_str()),
            }),
            name: edited.map_or("", |fish| &fish.name),
            is_name_locked,
            name_hint: match (is_name_locked, edited) {
                (true, _) => text("eco_fish_name_locked_hint"),
                (false, Some(_)) => text("eco_fish_rename_hint"),
                (false, None) => String::new(),
            },
            emoji: edited.map_or("🐟", |fish| &fish.emoji),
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

impl<'a> RewardForm<'a> {
    fn of(reward: &'a Reward, read: &Read, known: &Known) -> Self {
        let prize = reward.prize();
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
            offered: Offered::of(&[&prize], &read.items, &read.titles, &read.roles),
        }
    }
}

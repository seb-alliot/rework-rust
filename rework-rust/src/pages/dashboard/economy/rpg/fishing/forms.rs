//! The forms of a species and of a reward.
use runique::prelude::{serde_json::json, *};

use super::{
    RARITIES,
    bot_answers::{Answer, Fish, Reward},
};
use crate::{
    Known,
    figures::Figure,
    prizes::{Names, Offered, Prizes},
    titles,
};
use pages_core::dashboard::shared::{
    discord::emojis::Emojis,
    forms::form_choices::{Choice, SelectOption},
    writing::translated_texts::text,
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
pub(super) enum Form {
    Fish(FishForm),
    Reward(RewardForm),
}

#[derive(Serialize)]
pub(super) struct FishForm {
    title: String,
    saves: String,
    kept: String,
    pub(super) name: String,
    /// It is what finds the original again.
    is_name_locked: bool,
    name_hint: String,
    pub(super) emoji: String,
    rarities: Vec<SelectOption>,
    figures: [Figure; 2],
    is_on: bool,
    emojis: Emojis,
}

#[derive(Serialize)]
pub(super) struct RewardForm {
    title: String,
    saves: String,
    prizes: Prizes,
    points: [Figure; 1],
    offered: Offered,
}

impl Form {
    /// The one the address asks for.
    pub(super) async fn asked(
        answer: &Answer,
        roles: Vec<Choice>,
        known: &Known<'_>,
    ) -> Option<Self> {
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
    pub(super) fn of(edited: Option<&Fish>, known: &Known) -> Self {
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
    pub(super) async fn of(reward: &Reward, roles: Vec<Choice>, known: &Known<'_>) -> Self {
        let prize = reward.prize();
        let titles = titles::saved_titles(known.visit).await;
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

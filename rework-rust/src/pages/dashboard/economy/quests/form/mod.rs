//! The form of a quest: a saved one, a template or a blank one.
mod choices;

use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    Answer, HOURS_PER_DAY, HOURS_PER_WEEK, Quest, Reward,
    objectives::{OBJECTIVES, Template},
};
use choices::{ADDED, ObjectiveGroup, PlaceField, choice, keeping_all, objectives, windows};
use dashboard_frame::visit::server_choices::Places;
use form_shared::page_form::line_start;
use guild_quests::{formulaires as quests, formulaires::REWARDS};
use tools::{
    forms::form_choices::{Choice, SelectOption, with_missing_choices},
    writing::translated_texts::text,
};

/// The limits of `guild::quests`.
const LONGEST_MESSAGE: u32 = 1500;

/// Without the experience, always in the form.
const MOST_REWARDS: usize = quests::MOST_REWARDS - 1;

/// As a field `datetime-local` holds a time.
pub(super) const FIELD_TIME: &str = "%Y-%m-%dT%H:%M";

const USUAL_TARGET: i64 = 10;

const USUAL_COINS: i64 = 50;

const USUAL_LEVEL_XP: i64 = 25;

/// Monday first, by the number the bot gives them.
const WEEKDAYS: [(u8, &str); 7] = [
    (1, "quz_wd_1"),
    (2, "quz_wd_2"),
    (3, "quz_wd_3"),
    (4, "quz_wd_4"),
    (5, "quz_wd_5"),
    (6, "quz_wd_6"),
    (0, "quz_wd_0"),
];

/// What the choices of the form are made from.
pub(super) struct Known<'a> {
    pub answer: &'a Answer,
    pub places: Places,
    pub roles: Vec<Choice>,
    /// Of the page.
    pub address: &'a str,
    /// Its dates are written on the clock of the server.
    pub zone: Tz,
}

#[derive(Serialize)]
pub(super) struct Form {
    title: String,
    save: String,
    /// Where it is sent.
    saves: String,
    /// Where one more reward is asked for.
    adds: String,
    name: String,
    description: String,
    objectives: Vec<ObjectiveGroup>,
    target: i64,
    hours: i64,
    windows: Vec<SelectOption>,
    is_own_window: bool,
    is_repeatable: bool,

    /// Channels, categories and roles the quest counts in, or leaves out.
    places: Vec<PlaceField>,
    before: Vec<Choice>,
    before_id: String,
    min_length: Option<i64>,
    keywords: String,
    needs_attachment: bool,
    needs_link: bool,
    needs_mention: bool,
    weekdays: Vec<SelectOption>,
    hour_from: Option<u8>,
    hour_to: Option<u8>,
    active_from: String,
    active_until: String,

    coins: i64,
    level_xp: i64,
    rpg_xp: i64,
    rewards: Vec<RewardRow>,
    most_rewards: usize,
    /// The rewards to add, by their kind.
    added: Vec<Choice>,
    roles: Vec<Choice>,
    items: Vec<Choice>,
    giveaways: Vec<Choice>,
    channels: Vec<Choice>,
    longest_message: u32,
}

/// A reward added to the quest. The first line of the list is the experience.
#[derive(Serialize)]
pub(super) struct RewardRow {
    at: usize,
    /// What the names of its fields start with.
    start: String,
    #[serde(flatten)]
    saved: Option<Reward>,
}

impl RewardRow {
    pub fn of(at: usize, saved: Option<Reward>) -> Self {
        Self {
            at,
            start: line_start("", REWARDS, at),
            saved,
        }
    }
}

impl Known<'_> {
    pub fn form(self, edited: Option<&Quest>, template: Option<&Template>) -> Form {
        let conditions = edited
            .and_then(|quest| quest.conditions.clone())
            .unwrap_or_default();
        let hours = edited.map_or_else(
            || template.map_or(HOURS_PER_DAY, |start| start.hours),
            |quest| quest.window_hours,
        );
        let objective = edited
            .map(|quest| quest.objective.as_str())
            .or(template.map(|start| start.objective))
            .unwrap_or(OBJECTIVES[0].1[0].0);
        let is_own_window = ![HOURS_PER_DAY, HOURS_PER_WEEK].contains(&hours);
        let mut rewards = edited.map(Quest::rewards).unwrap_or_default();
        let level_xp = rewards.iter().find_map(|reward| match reward {
            Reward::LevelXp { amount } => Some(*amount),
            _ => None,
        });
        rewards.retain(|reward| reward.name().is_some());
        let written = |of_quest: fn(&Quest) -> &str, of_template: fn(&Template) -> &'static str| {
            edited
                .map(|quest| of_quest(quest).to_string())
                .or(template.map(|start| text(of_template(start))))
                .unwrap_or_default()
        };
        let before_id = edited.and_then(|quest| quest.prerequisite_quest_id.clone());
        let others = self
            .answer
            .definitions
            .iter()
            .filter(|quest| edited.is_none_or(|edited| edited.id != quest.id))
            .map(|quest| choice(&quest.id, quest.name.clone()))
            .collect();

        Form {
            title: text(if edited.is_some() {
                "quz_edit_title"
            } else {
                "que_create_title"
            }),
            save: text(if edited.is_some() {
                "quz_save"
            } else {
                "que_btn_create"
            }),
            saves: format!(
                "{}/save/{}",
                self.address,
                edited.map_or("new", |quest| &quest.id)
            ),
            adds: format!("{}/rewards/line", self.address),
            name: written(|quest| &quest.name, |start| start.name),
            description: written(|quest| &quest.description, |start| start.description),
            objectives: objectives(objective),
            target: edited.map_or_else(
                || template.map_or(USUAL_TARGET, |start| start.target),
                |quest| quest.target,
            ),
            hours,
            windows: windows(hours, is_own_window),
            is_own_window,
            is_repeatable: edited.is_some_and(|quest| quest.repeatable),

            places: self.place_fields(&conditions),
            before: with_missing_choices(others, &[&before_id], ""),
            before_id: before_id.unwrap_or_default(),
            min_length: conditions.min_length,
            keywords: conditions.keywords.join(", "),
            needs_attachment: conditions.require_attachment,
            needs_link: conditions.require_link,
            needs_mention: conditions.require_mention,
            weekdays: WEEKDAYS
                .iter()
                .map(|(day, name)| SelectOption {
                    value: day.to_string(),
                    label: text(name),
                    picked: conditions.weekdays.contains(day),
                })
                .collect(),
            hour_from: conditions.hour_from,
            hour_to: conditions.hour_to,
            active_from: date_field_value(edited.and_then(|quest| quest.active_from), &self.zone),
            active_until: date_field_value(edited.and_then(|quest| quest.active_until), &self.zone),

            coins: edited.map_or_else(
                || template.map_or(USUAL_COINS, |start| start.coins),
                |quest| quest.reward_coins,
            ),
            level_xp: match edited {
                Some(_) => level_xp.unwrap_or_default(),
                None => template.map_or(USUAL_LEVEL_XP, |start| start.level_xp),
            },
            rpg_xp: edited.map_or(0, |quest| quest.reward_xp),
            roles: keeping_all(self.roles, rewards.iter().filter_map(Reward::role)),
            items: keeping_all(
                self.answer
                    .items
                    .iter()
                    .map(|item| {
                        let emoji = item.emoji.as_deref().unwrap_or_default();
                        choice(
                            &item.id,
                            format!("{emoji} {}", item.name).trim().to_string(),
                        )
                    })
                    .collect(),
                rewards.iter().filter_map(Reward::item),
            ),
            giveaways: keeping_all(
                self.answer
                    .giveaways
                    .iter()
                    .map(|giveaway| choice(&giveaway.id, giveaway.prize.clone()))
                    .collect(),
                rewards.iter().filter_map(Reward::giveaway),
            ),
            channels: keeping_all(
                self.places.channels,
                rewards.iter().filter_map(Reward::channel),
            ),
            rewards: (1..)
                .zip(rewards)
                .map(|(at, reward)| RewardRow::of(at, Some(reward)))
                .collect(),
            most_rewards: MOST_REWARDS,
            added: ADDED
                .iter()
                .map(|(kind, name)| choice(kind, text(name)))
                .collect(),
            longest_message: LONGEST_MESSAGE,
        }
    }
}

impl Form {
    /// The kind of reward `id`, with its name.
    pub fn kind(&self, id: &str) -> Option<Choice> {
        self.added.iter().find(|kind| kind.id == id).cloned()
    }
}

impl Reward {
    fn role(&self) -> Option<&String> {
        match self {
            Self::Role { role_id, .. } => Some(role_id),
            _ => None,
        }
    }

    fn item(&self) -> Option<&String> {
        match self {
            Self::Item { item_id, .. } => Some(item_id),
            _ => None,
        }
    }

    fn giveaway(&self) -> Option<&String> {
        match self {
            Self::GiveawayEntry { giveaway_id } => Some(giveaway_id),
            _ => None,
        }
    }

    fn channel(&self) -> Option<&String> {
        match self {
            Self::Message { channel_id, .. } => channel_id.as_ref(),
            _ => None,
        }
    }
}

fn date_field_value(at: Option<DateTime<Utc>>, zone: &Tz) -> String {
    let written = at.map(|at| at.with_timezone(zone).format(FIELD_TIME).to_string());
    written.unwrap_or_default()
}

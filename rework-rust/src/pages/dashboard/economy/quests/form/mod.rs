//! The form of a quest: a saved one, a template or a blank one.
pub(super) mod choices;
mod opening;

use runique::chrono_tz::Tz;
use runique::{prelude::*, sea_orm::DbErr};
use std::{borrow::Cow, sync::LazyLock};

use super::{
    Answer, Conditions, HOURS_PER_DAY, HOURS_PER_WEEK, Quest, Reward, objectives::OBJECTIVES,
};
use choices::{
    Named, ObjectiveGroup, PlaceField, added, choice, keeping_all, named, objectives, windows,
};
use dashboard_frame::visit::{
    member_visit::Visit,
    server_choices::{self, Places},
};
use form_shared::page_form::line_start;
use guild_quests::{formulaires as quests, formulaires::REWARDS};
use tools::{
    forms::form_choices::{Choice, SelectOption},
    writing::translated_texts::text,
};

pub(super) use opening::Opening;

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

/// Without a quest to edit, the form asks nothing of where and when.
static NO_CONDITIONS: LazyLock<Conditions> = LazyLock::new(Conditions::default);

/// What the server has to pick from.
pub(super) struct Offered {
    places: Places,
    roles: Vec<Choice>,
    /// The dates of the form are written on the clock of the server.
    zone: Tz,
}

impl Offered {
    pub async fn read(engine: &AEngine, visit: &Visit) -> Result<Self, DbErr> {
        let (places, roles, zone) = tokio::join!(
            server_choices::places(visit),
            server_choices::roles(visit),
            visit.timezone(engine),
        );
        Ok(Self {
            places: places.unwrap_or_default(),
            roles: roles.unwrap_or_default(),
            zone: zone?,
        })
    }
}

/// What the choices of the form are made from.
pub(super) struct Known<'a> {
    pub answer: &'a Answer,
    pub offered: &'a Offered,
}

/// What the rewards are picked from.
#[derive(Serialize)]
pub(super) struct Lists<'a> {
    roles: Vec<Named<'a>>,
    items: Vec<Named<'a>>,
    giveaways: Vec<Named<'a>>,
    channels: Vec<Named<'a>>,
}

#[derive(Serialize)]
pub(super) struct Form<'a> {
    title: String,
    save: String,
    /// Where it is sent.
    saves: String,
    /// Where one more reward is asked for.
    adds: String,
    name: Cow<'a, str>,
    description: Cow<'a, str>,
    objectives: Vec<ObjectiveGroup>,
    target: i64,
    hours: i64,
    windows: [SelectOption; 3],
    is_own_window: bool,
    is_repeatable: bool,

    /// Channels, categories and roles the quest counts in, or leaves out.
    places: [PlaceField<'a>; 5],
    before: Vec<Named<'a>>,
    before_id: &'a str,
    min_length: Option<i64>,
    keywords: String,
    needs_attachment: bool,
    needs_link: bool,
    needs_mention: bool,
    weekdays: [SelectOption; 7],
    hour_from: Option<u8>,
    hour_to: Option<u8>,
    active_from: String,
    active_until: String,

    coins: i64,
    level_xp: i64,
    rpg_xp: i64,
    rewards: Vec<RewardRow<'a>>,
    most_rewards: usize,
    /// The rewards to add, by their kind.
    added: [Named<'static>; 4],
    #[serde(flatten)]
    lists: Lists<'a>,
    longest_message: u32,
}

/// A reward added to the quest. The first line of the list is the experience.
#[derive(Serialize)]
pub(super) struct RewardRow<'a> {
    at: usize,
    /// What the names of its fields start with.
    start: String,
    #[serde(flatten)]
    saved: Option<&'a Reward>,
}

impl<'a> RewardRow<'a> {
    pub fn of(at: usize, saved: Option<&'a Reward>) -> Self {
        Self {
            at,
            start: line_start("", REWARDS, at),
            saved,
        }
    }
}

impl<'a> Known<'a> {
    /// `address`: of the page.
    pub fn form(&self, opening: &Opening<'a>, address: &str) -> Form<'a> {
        let edited = opening.edited;
        let zone = &self.offered.zone;
        let conditions = edited.and_then(|quest| quest.conditions.as_ref());
        let conditions = conditions.unwrap_or(&NO_CONDITIONS);
        let hours = opening.number(
            |quest| quest.window_hours,
            |start| start.hours,
            HOURS_PER_DAY,
        );
        let objective = edited
            .map(|quest| quest.objective.as_str())
            .or(opening.template.map(|start| start.objective))
            .unwrap_or(OBJECTIVES[0].1[0].0);
        let is_own_window = ![HOURS_PER_DAY, HOURS_PER_WEEK].contains(&hours);
        let rewards = opening.rewards();
        let level_xp = rewards.iter().find_map(|reward| match reward {
            Reward::LevelXp { amount } => Some(*amount),
            _ => None,
        });
        let before = edited.and_then(|quest| quest.prerequisite_quest_id.as_ref());
        let (title, save) = if edited.is_some() {
            ("quz_edit_title", "quz_save")
        } else {
            ("que_create_title", "que_btn_create")
        };
        Form {
            title: text(title),
            save: text(save),
            saves: format!("{address}/save/{}", edited.map_or("new", |quest| &quest.id)),
            adds: format!("{address}/rewards/line"),
            name: opening.written(|quest| &quest.name, |start| start.name),
            description: opening.written(|quest| &quest.description, |start| start.description),
            objectives: objectives(objective),
            target: opening.number(|quest| quest.target, |start| start.target, USUAL_TARGET),
            hours,
            windows: windows(hours, is_own_window),
            is_own_window,
            is_repeatable: edited.is_some_and(|quest| quest.repeatable),
            places: self.place_fields(conditions),
            before: self.others(edited, before),
            before_id: before.map_or("", String::as_str),
            min_length: conditions.min_length,
            keywords: conditions.keywords.join(", "),
            needs_attachment: conditions.require_attachment,
            needs_link: conditions.require_link,
            needs_mention: conditions.require_mention,
            weekdays: WEEKDAYS.map(|(day, name)| SelectOption {
                value: day.to_string(),
                label: text(name),
                picked: conditions.weekdays.contains(&day),
            }),
            hour_from: conditions.hour_from,
            hour_to: conditions.hour_to,
            active_from: date_field_value(edited.and_then(|quest| quest.active_from), zone),
            active_until: date_field_value(edited.and_then(|quest| quest.active_until), zone),
            coins: opening.number(|quest| quest.reward_coins, |start| start.coins, USUAL_COINS),
            level_xp: match edited {
                Some(_) => level_xp.unwrap_or_default(),
                None => opening
                    .template
                    .map_or(USUAL_LEVEL_XP, |start| start.level_xp),
            },
            rpg_xp: edited.map_or(0, |quest| quest.reward_xp),
            rewards: (1..)
                .zip(rewards.iter().filter(|reward| reward.name().is_some()))
                .map(|(at, reward)| RewardRow::of(at, Some(reward)))
                .collect(),
            most_rewards: MOST_REWARDS,
            added: added(),
            lists: self.lists(rewards),
            longest_message: LONGEST_MESSAGE,
        }
    }

    /// The quests that may come before the one `edited`.
    fn others(&self, edited: Option<&Quest>, before: Option<&'a String>) -> Vec<Named<'a>> {
        let others = self.answer.definitions.iter();
        let others = others.filter(|quest| edited.is_none_or(|edited| edited.id != quest.id));
        let others = others.map(|quest| choice(&quest.id, quest.name.as_str()));
        keeping_all(others, before.into_iter())
    }

    /// What `rewards`, and those added to them, are picked from.
    pub fn lists(&self, rewards: &'a [Reward]) -> Lists<'a> {
        let items = self.answer.items.iter().map(|item| {
            let emoji = item.emoji.as_deref().unwrap_or_default();
            let name = format!("{emoji} {}", item.name);
            choice(&item.id, name.trim().to_string())
        });
        let giveaways = self.answer.giveaways.iter();
        let giveaways = giveaways.map(|giveaway| choice(&giveaway.id, giveaway.prize.as_str()));
        Lists {
            roles: keeping_all(
                named(&self.offered.roles),
                rewards.iter().filter_map(Reward::role),
            ),
            items: keeping_all(items, rewards.iter().filter_map(Reward::item)),
            giveaways: keeping_all(giveaways, rewards.iter().filter_map(Reward::giveaway)),
            channels: keeping_all(
                named(&self.offered.places.channels),
                rewards.iter().filter_map(Reward::channel),
            ),
        }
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

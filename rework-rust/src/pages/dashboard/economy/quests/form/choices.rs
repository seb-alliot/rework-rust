//! What the form offers: the objectives, the windows, the places.
use runique::prelude::*;
use std::borrow::Cow;

use super::Known;
use crate::{Conditions, HOURS_PER_DAY, HOURS_PER_WEEK, objectives::OBJECTIVES};
use tools::{
    forms::form_choices::{Choice, SelectOption},
    writing::translated_texts::text,
};

/// As `forms/searchable_select.html` and `forms/multi_select.html` take it.
#[derive(Serialize)]
pub(crate) struct Named<'a> {
    pub(crate) id: &'a str,
    name: Cow<'a, str>,
}

/// The rewards that can be added, by the name the bot gives them.
const ADDED: [(&str, &str); 4] = [
    ("ROLE", "quz_rew_type_role"),
    ("ITEM", "quz_rew_type_item"),
    ("GIVEAWAY_ENTRY", "quz_rew_type_giveaway"),
    ("MESSAGE", "quz_rew_type_message"),
];

pub(super) fn added() -> [Named<'static>; 4] {
    ADDED.map(|(id, name)| choice(id, text(name)))
}

/// The kind of reward `id`, with its name.
pub(crate) fn kind(id: &str) -> Option<Named<'static>> {
    let (id, name) = ADDED.into_iter().find(|(kind, _)| *kind == id)?;
    Some(choice(id, text(name)))
}

#[derive(Serialize)]
pub(super) struct ObjectiveGroup {
    label: String,
    objectives: Vec<SelectOption>,
}

#[derive(Serialize)]
pub(super) struct PlaceField<'a> {
    pub(super) id: &'static str,
    pub(super) name: &'static str,
    label: String,
    choices: Vec<Named<'a>>,
    picked: &'a [String],
}

impl<'a> Known<'a> {
    pub(super) fn place_fields(&self, conditions: &'a Conditions) -> [PlaceField<'a>; 5] {
        let (places, roles) = (&self.offered.places, &self.offered.roles);
        let (channels, categories) = (&places.channels, &places.categories);
        [
            (
                "channels",
                "conditions.channelIds",
                "quz_cond_channels",
                channels,
                &conditions.channel_ids,
            ),
            (
                "excluded-channels",
                "conditions.excludeChannelIds",
                "quz_cond_exclude_channels",
                channels,
                &conditions.exclude_channel_ids,
            ),
            (
                "categories",
                "conditions.categoryIds",
                "quz_cond_categories",
                categories,
                &conditions.category_ids,
            ),
            (
                "roles",
                "conditions.roleIds",
                "quz_cond_roles",
                roles,
                &conditions.role_ids,
            ),
            (
                "excluded-roles",
                "conditions.excludeRoleIds",
                "quz_cond_exclude_roles",
                roles,
                &conditions.exclude_role_ids,
            ),
        ]
        .map(|(id, name, label, choices, picked)| PlaceField {
            id,
            name,
            label: text(label),
            choices: keeping_all(named(choices), picked.iter()),
            picked,
        })
    }
}

pub(super) fn objectives(picked: &str) -> Vec<ObjectiveGroup> {
    OBJECTIVES
        .iter()
        .map(|(label, objectives)| ObjectiveGroup {
            label: text(label),
            objectives: objectives
                .iter()
                .map(|(key, name)| SelectOption {
                    value: String::from(*key),
                    label: text(name),
                    picked: *key == picked,
                })
                .collect(),
        })
        .collect()
}

pub(super) fn windows(hours: i64, is_own: bool) -> [SelectOption; 3] {
    let usual = |of: i64, name| SelectOption {
        value: of.to_string(),
        label: text(name),
        picked: of == hours,
    };
    [
        usual(HOURS_PER_DAY, "que_freq_daily"),
        usual(HOURS_PER_WEEK, "que_freq_weekly"),
        SelectOption {
            value: String::new(),
            label: text("quz_window_custom"),
            picked: is_own,
        },
    ]
}

pub(super) fn choice<'a>(id: &'a str, name: impl Into<Cow<'a, str>>) -> Named<'a> {
    Named {
        id,
        name: name.into(),
    }
}

pub(super) fn named(choices: &[Choice]) -> impl Iterator<Item = Named<'_>> {
    choices
        .iter()
        .map(|picked| choice(&picked.id, picked.name.as_str()))
}

/// `choices`, with the `saved` ones they lack, by their id: a form would otherwise
/// erase them when it is saved.
pub(super) fn keeping_all<'a>(
    choices: impl Iterator<Item = Named<'a>>,
    saved: impl Iterator<Item = &'a String>,
) -> Vec<Named<'a>> {
    let mut choices: Vec<_> = choices.collect();
    for id in saved {
        if !choices.iter().any(|choice| choice.id == id) {
            choices.push(choice(id, id.trim()));
        }
    }
    choices
}

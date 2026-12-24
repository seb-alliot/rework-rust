//! What the form offers: the objectives, the windows, the places.
use runique::prelude::*;

use super::Known;
use crate::{Conditions, HOURS_PER_DAY, HOURS_PER_WEEK, objectives::OBJECTIVES};
use pages_core::dashboard::shared::{
    forms::form_choices::{Choice, SelectOption, with_missing_choices},
    writing::translated_texts::text,
};

/// The rewards that can be added, by the name the bot gives them.
pub(super) const ADDED: [(&str, &str); 4] = [
    ("ROLE", "quz_rew_type_role"),
    ("ITEM", "quz_rew_type_item"),
    ("GIVEAWAY_ENTRY", "quz_rew_type_giveaway"),
    ("MESSAGE", "quz_rew_type_message"),
];

#[derive(Serialize)]
pub(super) struct ObjectiveGroup {
    label: String,
    objectives: Vec<SelectOption>,
}

#[derive(Serialize)]
pub(super) struct PlaceField {
    pub(super) id: &'static str,
    pub(super) name: &'static str,
    label: String,
    choices: Vec<Choice>,
    picked: Vec<String>,
}

impl Known<'_> {
    pub(super) fn place_fields(&self, conditions: &Conditions) -> Vec<PlaceField> {
        let (channels, categories) = (&self.places.channels, &self.places.categories);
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
                &self.roles,
                &conditions.role_ids,
            ),
            (
                "excluded-roles",
                "conditions.excludeRoleIds",
                "quz_cond_exclude_roles",
                &self.roles,
                &conditions.exclude_role_ids,
            ),
        ]
        .into_iter()
        .map(|(id, name, label, choices, picked)| PlaceField {
            id,
            name,
            label: text(label),
            choices: keeping_all(choices.clone(), picked.iter()),
            picked: picked.clone(),
        })
        .collect()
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

pub(super) fn windows(hours: i64, is_own: bool) -> Vec<SelectOption> {
    let usual = |of: i64, name| SelectOption {
        value: of.to_string(),
        label: text(name),
        picked: of == hours,
    };
    vec![
        usual(HOURS_PER_DAY, "que_freq_daily"),
        usual(HOURS_PER_WEEK, "que_freq_weekly"),
        SelectOption {
            value: String::new(),
            label: text("quz_window_custom"),
            picked: is_own,
        },
    ]
}

pub(super) fn choice(id: &str, name: String) -> Choice {
    Choice {
        id: id.to_owned(),
        name,
    }
}

pub(super) fn keeping_all<'a>(
    choices: Vec<Choice>,
    saved: impl Iterator<Item = &'a String>,
) -> Vec<Choice> {
    let saved: Vec<_> = saved.cloned().map(Some).collect();
    with_missing_choices(choices, &saved.iter().collect::<Vec<_>>(), "")
}

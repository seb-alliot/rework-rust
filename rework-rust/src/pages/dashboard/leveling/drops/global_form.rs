//! The settings all the kinds share, as the first tab shows them.
use runique::prelude::*;

use super::{
    rules::{self, Range},
    saved::Global,
    steps::{self, Slider},
};
use pages_core::dashboard::shared::{
    forms::form_choices::{Choice, SelectOption, with_missing_choices},
    writing::translated_texts::{text, text_with},
};

#[derive(Serialize)]
pub struct GlobalForm {
    channels: Vec<Choice>,
    channel_id: String,
    roles: Vec<Choice>,
    mention_role_id: String,
    mentions_jackpot_only: bool,
    lifetime: i64,
    lifetime_range: Range,
    lifetime_presets: String,
    delete_after: Vec<SelectOption>,
    jackpot: Jackpot,
    rules: Rules,
}

#[derive(Serialize)]
struct Jackpot {
    is_on: bool,
    chances: Vec<SelectOption>,
    multipliers: Vec<SelectOption>,
    slider: Slider,
}

/// Who may claim. A rule that is off is an empty field.
#[derive(Serialize)]
struct Rules {
    daily_limit: String,
    daily_most: i64,
    min_member_days: String,
    member_days_most: i64,
    role_id: String,
    is_active: bool,
    /// Discord no longer has the required role: the bot ignores the rule.
    is_role_missing: bool,
}

impl GlobalForm {
    /// `channels` and `roles`: `None` when Discord doesn't answer.
    pub fn of(saved: &Global, channels: Option<Vec<Choice>>, roles: Option<Vec<Choice>>) -> Self {
        let rules = &saved.drop_claim_rules;
        let is_role_missing = match (&rules.required_role_id, &roles) {
            (Some(id), Some(roles)) if !roles.is_empty() => {
                !roles.iter().any(|role| role.id == *id)
            }
            _ => false,
        };
        let channels =
            with_missing_choices(channels.unwrap_or_default(), &[&saved.drop_channel_id], "#");
        let roles = with_missing_choices(
            roles.unwrap_or_default(),
            &[&saved.drop_mention_role_id, &rules.required_role_id],
            "@",
        );
        Self {
            channels,
            channel_id: saved.drop_channel_id.clone().unwrap_or_default(),
            roles,
            mention_role_id: saved.drop_mention_role_id.clone().unwrap_or_default(),
            mentions_jackpot_only: saved.drop_mention_jackpot_only,
            lifetime: saved.drop_lifetime_minutes,
            lifetime_range: rules::LIFETIME_MINUTES,
            lifetime_presets: rules::presets_within(
                &rules::LIFETIME_PRESETS,
                rules::LIFETIME_MINUTES,
            ),
            delete_after: rules::DELETE_AFTER
                .iter()
                .map(|&minutes| SelectOption {
                    value: minutes.to_string(),
                    label: delete_after(minutes),
                    picked: minutes == saved.drop_delete_after_minutes,
                })
                .collect(),
            jackpot: Jackpot {
                is_on: saved.drop_jackpot_enabled,
                chances: choices(
                    &rules::JACKPOT_CHANCES,
                    saved.drop_jackpot_chance,
                    "drop_jackpot_chance_option",
                ),
                multipliers: choices(
                    &rules::JACKPOT_MULTIPLIERS,
                    saved.drop_jackpot_multiplier,
                    "drop_jackpot_multiplier_option",
                ),
                slider: steps::jackpot(),
            },
            rules: Rules {
                daily_limit: count_unless_zero(rules.daily_limit),
                daily_most: rules::CLAIM_DAILY_MOST,
                min_member_days: count_unless_zero(rules.min_member_days),
                member_days_most: rules::CLAIM_MEMBER_DAYS_MOST,
                role_id: rules.required_role_id.clone().unwrap_or_default(),
                is_active: rules.daily_limit > 0
                    || rules.min_member_days > 0
                    || rules.required_role_id.is_some(),
                is_role_missing,
            },
        }
    }
}

fn count_unless_zero(count: i64) -> String {
    if count > 0 {
        count.to_string()
    } else {
        String::new()
    }
}

/// « 30 minutes après la fin », « 6 h après la fin ».
fn delete_after(minutes: i64) -> String {
    if minutes == 0 {
        text("drop_delete_after_never")
    } else if minutes < 60 {
        text_with(
            "drop_delete_after_minutes",
            &[("count", &minutes.to_string())],
        )
    } else {
        text_with(
            "drop_delete_after_hours",
            &[("count", &(minutes / 60).to_string())],
        )
    }
}

fn choices(counts: &[i64], picked: i64, name: &str) -> Vec<SelectOption> {
    counts
        .iter()
        .map(|&count| SelectOption {
            value: count.to_string(),
            label: text_with(name, &[("count", &count.to_string())]),
            picked: count == picked,
        })
        .collect()
}

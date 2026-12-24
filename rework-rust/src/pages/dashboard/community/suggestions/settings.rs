//! Where the suggestions go, who sends them and how they are decided.
use runique::prelude::*;

use super::answer::{Answer, Config, Labels, Status};
use guild_suggestions::formulaires::roles_shown;
use pages_core::dashboard::{
    layout::page_frame::Overview,
    shared::{
        forms::{
            form_choices::{self, Choice, with_missing_choices},
            number_limits::{Folded, Limits, ranged},
        },
        page::member_visit::Visit,
        writing::translated_texts::{text, text_with},
    },
};

/// The limits of the bot (`packages/shared/src/suggestions/policy.ts`).
const MOST_ROLES: u32 = 25;
const MOST_CATEGORIES: u32 = 10;
const LONGEST_CATEGORY: u32 = 32;
const THRESHOLD: (i64, i64) = (2, 1000);
const COOLDOWN: (i64, i64) = (0, 10_080);
const DAYS: (i64, i64) = (0, 365);
const XP: (i64, i64) = (0, 5_000);
const COINS: (i64, i64) = (0, 100_000);
/// What the threshold is once turned on.
const USUAL_THRESHOLD: i64 = 10;

/// The votes of the preview: they can't be taken for a real score.
const PREVIEW_VOTES: (i64, i64) = (12, 3);

#[derive(Serialize)]
pub struct Settings {
    config: Config,
    channels: Vec<Choice>,
    roles: Vec<Choice>,
    /// What `SuggestionSettings` compares the roles sent with.
    roles_shown: String,
    most_roles: u32,
    roles_full: String,
    preview: Option<Preview>,
    xp: Limits,
    coins: Limits,
    threshold: Limits,
    threshold_value: i64,
    cooldown: Limits,
    days: Limits,
    most_categories: u32,
    longest_category: u32,
    categories_hint: String,
    guards: Folded,
}

#[derive(Serialize)]
struct Preview {
    labels: Labels,
    statuses: Vec<PreviewStatus>,
    title: String,
    content: String,
    response: String,
    up: i64,
    down: i64,
}

/// As `components/actions/segmented.html` takes it.
#[derive(Serialize)]
struct PreviewStatus {
    value: &'static str,
    label: String,
}

pub async fn load(visit: &Visit, state: &Overview, answer: Answer) -> Settings {
    let (channels, roles) = tokio::join!(
        form_choices::writable_channels(visit),
        form_choices::roles(visit),
    );
    let config = answer.config;
    // Without Discord's answer, nothing says that they are gone.
    let gone = text("suggestions_channel_unknown");
    let gone = if channels.is_some() { &gone } else { "" };
    let limits = |range, hint| Limits::of(range, hint, "suggestions_range_error");
    // What the author gets is nothing while the module that gives it is off.
    let reward = |range, module: &str, off: &str| {
        let hint = if state.is_on(module) {
            ranged("suggestions_range_hint", range)
        } else {
            text(off)
        };
        limits(range, hint)
    };
    let saved_roles: Vec<Option<String>> =
        config.allowed_role_ids.iter().cloned().map(Some).collect();
    Settings {
        channels: with_missing_choices(channels.unwrap_or_default(), &[&config.channel_id], gone),
        roles: with_missing_choices(
            roles.unwrap_or_default(),
            &saved_roles.iter().collect::<Vec<_>>(),
            "",
        ),
        roles_shown: roles_shown(&config.allowed_role_ids),
        most_roles: MOST_ROLES,
        roles_full: text_with(
            "suggestions_roles_too_many",
            &[("max", &MOST_ROLES.to_string())],
        ),
        preview: answer.message_labels.map(Preview::of),
        xp: reward(XP, "leveling", "suggestions_reward_xp_module_off"),
        coins: reward(COINS, "economy", "suggestions_reward_coins_module_off"),
        threshold: limits(THRESHOLD, ranged("suggestions_range_hint", THRESHOLD)),
        threshold_value: config.vote_threshold.unwrap_or(USUAL_THRESHOLD),
        cooldown: limits(COOLDOWN, text("suggestions_guards_cooldown_hint")),
        days: limits(DAYS, text("suggestions_guards_days_hint")),
        most_categories: MOST_CATEGORIES,
        longest_category: LONGEST_CATEGORY,
        categories_hint: text_with(
            "suggestions_categories_desc",
            &[("max", &MOST_CATEGORIES.to_string())],
        ),
        guards: Folded {
            some: text("suggestions_guards_summary"),
            none: text("suggestions_guards_off"),
            wrong: text("suggestions_tab_to_fix"),
        },
        config,
    }
}

impl Preview {
    fn of(labels: Labels) -> Self {
        let (up, down) = PREVIEW_VOTES;
        Self {
            labels,
            statuses: Status::ALL
                .into_iter()
                .map(|status| PreviewStatus {
                    value: status.code(),
                    label: text(status.label()),
                })
                .collect(),
            title: text("suggestions_preview_title"),
            content: text("suggestions_preview_content"),
            response: text("suggestions_preview_response"),
            up,
            down,
        }
    }
}

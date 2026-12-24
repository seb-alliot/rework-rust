//! What gets there, from how many votes and where it goes.
use runique::prelude::*;

use super::{
    answer::{Answer, Blocked, Config, Labels},
    cards::named,
};
use pages_core::dashboard::shared::forms::shown_choices::PickedMember;
use pages_core::dashboard::{
    layout::page_frame::Overview,
    shared::{
        discord::emojis::Emojis,
        forms::{
            form_choices::{self, Choice, with_missing_choices},
            number_limits::{Limits, ranged},
        },
        page::member_visit::Visit,
        people::role_tiers::{RoleTiers, names_of},
        writing::translated_texts::{Texts, text, text_with, texts},
    },
};

/// The limits of the bot (`packages/shared/src/starboard/policy.ts`).
const THRESHOLD: (i64, i64) = (1, 1000);
const DAYS: (i64, i64) = (0, 365);
const XP: (i64, i64) = (0, 5_000);
const COINS: (i64, i64) = (0, 100_000);
const MOST_EMOJIS: u32 = 10;
const MOST_THRESHOLDS: u32 = 25;
const MOST_BLOCKED: u32 = 100;
/// How far a new tier is from the highest.
pub const TIER_STEP: i64 = 5;
/// What the names of the texts of the tiers start with.
pub const TIER_TEXTS: &str = "starboard_tiers";

#[derive(Serialize)]
pub struct Settings {
    config: Config,
    channels: Vec<Choice>,
    threshold: Limits,
    preview: Option<Preview>,
    emojis: Emojis,
    most_emojis: u32,
    xp: Limits,
    coins: Limits,
    /// The roles that the bot can't give.
    refused: Option<String>,
    tiers: RoleTiers,
    max_age: Limits,
    own_thresholds: OwnThresholds,
    blocked: Vec<PickedMember>,
    most_blocked: u32,
}

/// Filled by `message_preview.js`.
#[derive(Serialize)]
struct Preview {
    title: String,
    text: String,
    channel: String,
    jump_label: String,
    footer: String,
}

/// The channels with a threshold of their own.
#[derive(Serialize)]
struct OwnThresholds {
    rows: Vec<OwnThreshold>,
    hint: String,
    most: u32,
    min: i64,
    max: i64,
    refused: String,
}

#[derive(Serialize)]
struct OwnThreshold {
    channel_id: String,
    name: String,
    value: i64,
}

/// A line just added, as `pages/dashboard/community/_channel_threshold_line.html`
/// takes it.
#[derive(Serialize)]
pub struct NewThreshold {
    own: OwnThresholds,
    line: OwnThreshold,
    text: Texts,
}

pub async fn load(
    visit: &Visit,
    state: &Overview,
    answer: Answer,
    channels: Vec<Choice>,
) -> Settings {
    let roles = form_choices::roles(visit).await;
    let config = answer.config;
    let limits = |range, hint| Limits::of(range, hint, "starboard_range_error");
    // What the author gets is nothing while the module that gives it is off.
    let reward = |range, module: &str, off: &str| {
        let hint = if state.is_on(module) {
            ranged("starboard_range_hint", range)
        } else {
            text(off)
        };
        limits(range, hint)
    };
    let refused = names_of(&answer.unmanageable_tier_role_ids, roles.as_deref());
    // Without Discord's answer, nothing says that they are gone.
    let gone = text("starboard_channel_unknown");
    let gone = if channels.is_empty() { "" } else { &gone };
    let listed: Vec<Option<String>> = [
        &config.watched_channels,
        &config.ignored_channels,
        &config.auto_react_channels,
    ]
    .into_iter()
    .flatten()
    .cloned()
    .map(Some)
    .chain([config.channel_id.clone()])
    .collect();
    Settings {
        threshold: limits(THRESHOLD, text("starboard_threshold_hint")),
        preview: answer.message_labels.map(Preview::of),
        emojis: Emojis::of(visit.guild_id()),
        most_emojis: MOST_EMOJIS,
        xp: reward(XP, "leveling", "starboard_reward_xp_module_off"),
        coins: reward(COINS, "economy", "starboard_reward_coins_module_off"),
        refused: (!refused.is_empty()).then(|| {
            text_with(
                "starboard_tiers_unmanageable_desc",
                &[("roles", &refused.join(", "))],
            )
        }),
        tiers: RoleTiers::of(config.tiers.clone(), roles, TIER_TEXTS),
        max_age: limits(DAYS, text("starboard_max_age_hint")),
        own_thresholds: OwnThresholds::of(&config, &channels),
        blocked: blocked(&config.blocked_user_ids, answer.blocked_members),
        most_blocked: MOST_BLOCKED,
        channels: with_missing_choices(channels, &listed.iter().collect::<Vec<_>>(), gone),
        config,
    }
}

impl Preview {
    fn of(labels: Labels) -> Self {
        Self {
            title: text("starboard_preview_author"),
            text: text("starboard_preview_content"),
            channel: text("starboard_preview_channel"),
            jump_label: labels.jump_button,
            footer: labels.footer_votes,
        }
    }
}

impl NewThreshold {
    /// `threshold`: the one of the other channels, as it is written.
    pub fn of(channel: &Choice, threshold: Option<i64>) -> Self {
        Self {
            own: OwnThresholds::with(Vec::new()),
            line: OwnThreshold {
                channel_id: channel.id.clone(),
                name: channel.name.clone(),
                value: threshold.unwrap_or(THRESHOLD.0),
            },
            text: texts(&[
                "starboard_channel_threshold_input",
                "starboard_channel_threshold_remove",
            ]),
        }
    }
}

impl OwnThresholds {
    fn of(config: &Config, channels: &[Choice]) -> Self {
        let rows = config.channel_thresholds.iter();
        let rows = rows.map(|(id, value)| OwnThreshold {
            name: named(Some(id), channels),
            channel_id: id.clone(),
            value: *value,
        });
        Self::with(rows.collect())
    }

    fn with(rows: Vec<OwnThreshold>) -> Self {
        let most = MOST_THRESHOLDS.to_string();
        let (min, max) = THRESHOLD;
        Self {
            rows,
            hint: text_with("starboard_channel_thresholds_hint", &[("max", &most)]),
            most: MOST_THRESHOLDS,
            min,
            max,
            refused: text_with(
                "starboard_channel_thresholds_invalid",
                &[
                    ("min", &min.to_string()),
                    ("max", &max.to_string()),
                    ("count", &most),
                ],
            ),
        }
    }
}

/// Those the bot doesn't name keep their id.
fn blocked(ids: &[String], members: Vec<Blocked>) -> Vec<PickedMember> {
    let mut known: HashMap<String, Blocked> = members
        .into_iter()
        .map(|member| (member.user_id.clone(), member))
        .collect();
    ids.iter()
        .map(|id| {
            let member = known.remove(id);
            let (name, avatar_url) =
                member.map_or((None, None), |member| (member.name, member.avatar_url));
            PickedMember {
                id: id.clone(),
                name: name.unwrap_or_else(|| id.clone()),
                avatar_url,
            }
        })
        .collect()
}

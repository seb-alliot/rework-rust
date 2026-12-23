//! What earns XP, and what doesn't.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::{
    answer::{Answer, Clans, Config},
    level_curve::GAIN_STEPS,
    step_of,
    steps::{Slider, names},
};
use crate::pages::dashboard::shared::{
    form_choices::{self, Choice, keeping},
    member_visit::Visit,
    translated_texts::text_with,
};

/// The length of a message that earns the most, and how much.
const LENGTH_STEPS: [(i64, f64); 5] = [(300, 1.3), (250, 1.5), (200, 2.0), (150, 2.5), (100, 3.0)];

#[derive(Serialize)]
pub struct GainsTab {
    xp_min: i64,
    xp_max: i64,
    cooldown_seconds: i64,
    vocal_xp_per_min: i64,
    voice_require_unmuted: bool,
    voice_require_undeafened: bool,
    voice_ignore_afk_channel: bool,
    voice_min_members: i64,
    daily_xp_cap: i64,
    has_length_bonus: bool,
    length_threshold: i64,
    length_most: String,
    length_step: &'static str,
    gains: Slider,
    length: Slider,

    blacklist: Vec<Choice>,
    /// Text and voice channels, and categories.
    places: Vec<Choice>,
    barred_places: Vec<String>,
    barred_roles: Vec<String>,
    /// All the roles, with the saved ones Discord no longer has.
    roles: Vec<Choice>,
    channels: Vec<Choice>,
    ignored_channels: Vec<String>,
    ignored_roles: Vec<String>,
    /// The roles that may still be given a multiplier.
    free_roles: Vec<Choice>,
    multipliers: Vec<Multiplier>,
    /// Those of the clans that won the season, set by the bot.
    winners: Vec<Multiplier>,
}

#[derive(Serialize)]
struct Multiplier {
    role_id: String,
    role: String,
    times: String,
    /// Discord no longer has it.
    is_gone: bool,
}

pub async fn load(visit: &Visit, answer: &Answer, clans: Option<&Clans>) -> GainsTab {
    let config = &answer.config;
    let (channels, voices, places, roles) = tokio::join!(
        form_choices::writable_channels(visit),
        form_choices::voice_channels(visit),
        form_choices::places(visit),
        form_choices::roles(visit),
    );
    let channels = channels.unwrap_or_default();
    let mut everywhere = channels.clone();
    everywhere.extend(voices.unwrap_or_default());
    everywhere.extend(places.unwrap_or_default().categories);

    let winners: Vec<Multiplier> = clans
        .filter(|clans| clans.clan_reward_xp_boost)
        .into_iter()
        .flat_map(|clans| {
            clans
                .winners()
                .filter_map(move |clan| Some((clans, clan.role_id.as_ref()?)))
        })
        .map(|(clans, id)| Multiplier::of(id, clans.clan_reward_xp_boost_rate, roles.as_deref()))
        .collect();
    let roles_known = roles.clone().unwrap_or_default();
    GainsTab {
        xp_min: config.xp_min,
        xp_max: config.xp_max,
        cooldown_seconds: config.cooldown_seconds,
        vocal_xp_per_min: config.vocal_xp_per_min,
        voice_require_unmuted: config.voice_require_unmuted,
        voice_require_undeafened: config.voice_require_undeafened,
        voice_ignore_afk_channel: config.voice_ignore_afk_channel,
        voice_min_members: config.voice_min_members,
        daily_xp_cap: config.daily_xp_cap,
        has_length_bonus: config.length_bonus_enabled,
        length_threshold: config.length_bonus_threshold,
        length_most: config.length_bonus_max_multiplier.to_string(),
        length_step: step_of(config.length_bonus_max_multiplier),
        gains: Slider {
            steps: json!(GAIN_STEPS),
            names: names("lv_gains_level"),
        },
        length: Slider {
            steps: LENGTH_STEPS
                .iter()
                .map(|(threshold, most)| {
                    json!({"lengthBonusThreshold": threshold, "lengthBonusMaxMultiplier": most})
                })
                .collect(),
            names: names("lv_length_bonus_step"),
        },
        blacklist: config
            .progression_blacklist_user_ids
            .iter()
            .map(|id| Choice {
                id: id.clone(),
                name: answer.blacklist_names.get(id).unwrap_or(id).clone(),
            })
            .collect(),
        places: with_saved(everywhere, &config.progression_blacklist_channel_ids, "#"),
        barred_places: config.progression_blacklist_channel_ids.clone(),
        barred_roles: config.progression_blacklist_role_ids.clone(),
        roles: with_saved(
            roles_known.clone(),
            &[
                config.ignored_roles.as_slice(),
                config.progression_blacklist_role_ids.as_slice(),
            ]
            .concat(),
            "@",
        ),
        channels: with_saved(channels, &config.ignored_channels, "#"),
        ignored_channels: config.ignored_channels.clone(),
        ignored_roles: config.ignored_roles.clone(),
        free_roles: roles_known
            .into_iter()
            .filter(|role| !winners.iter().any(|winner| winner.role_id == role.id))
            .collect(),
        multipliers: multipliers(config, roles.as_deref()),
        winners,
    }
}

/// What a form must keep, even gone from the server.
fn with_saved(choices: Vec<Choice>, saved: &[String], mark: &str) -> Vec<Choice> {
    let saved: Vec<Option<String>> = saved.iter().cloned().map(Some).collect();
    keeping(choices, &saved.iter().collect::<Vec<_>>(), mark)
}

fn multipliers(config: &Config, roles: Option<&[Choice]>) -> Vec<Multiplier> {
    config
        .xp_multipliers
        .iter()
        .flatten()
        .filter_map(|(id, times)| Some(Multiplier::of(id, Value::as_f64(times)?, roles)))
        .collect()
}

impl Multiplier {
    fn of(id: &str, times: f64, roles: Option<&[Choice]>) -> Self {
        let known = roles.and_then(|roles| roles.iter().find(|role| role.id == id));
        Self {
            role_id: id.to_string(),
            role: known.map_or_else(
                || text_with("lv_unknown_role", &[("id", id)]),
                |role| role.name.clone(),
            ),
            times: times.to_string(),
            is_gone: roles.is_some() && known.is_none(),
        }
    }
}

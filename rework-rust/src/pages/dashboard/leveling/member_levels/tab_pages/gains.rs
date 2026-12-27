//! What earns XP, and what doesn't.
use runique::prelude::serde_json::json;
use runique::{http::request::Request as Page, prelude::*};

use super::boosts::Boosts;
use crate::{
    answer::{Answer, Clans},
    level_curve::GAIN_STEPS,
    step_of,
    steps::names,
};
use dashboard_frame::visit::{member_visit::Visit, server_choices};
use form_shared::settings_parts::{ON, field_text};
use guild_leveling::formulaires::{RoleMultiplier, XpGains};
use tools::{
    forms::{
        form_choices::{Choice, with_missing_ids},
        shown_choices::Slider,
    },
    writing::{clock::Clock, translated_texts::text_with},
};

/// The length of a message that earns the most, and how much.
const LENGTH_STEPS: [(i64, f64); 5] = [(300, 1.3), (250, 1.5), (200, 2.0), (150, 2.5), (100, 3.0)];

#[derive(Serialize)]
pub struct GainsTab {
    form: XpGains,
    has_length_bonus: bool,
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
    multipliers: Multipliers,
    boosts: Boosts,
}

/// The multipliers of the roles, saved with the rest of the tab.
#[derive(Serialize)]
pub struct Multipliers {
    /// The roles that may still be given one.
    free_roles: Vec<Choice>,
    rows: Vec<Multiplier>,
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

/// `sent`: the form that was refused.
pub fn load(
    visit: &Visit,
    answer: &Answer,
    clans: Option<&Clans>,
    request: &Page,
    sent: Option<XpGains>,
    clock: Clock,
) -> impl Future<Output = GainsTab> {
    Box::pin(async move {
        let config = &answer.config;
        let form = sent.unwrap_or_else(|| config.form(request, XpGains::NAME));
        let (channels, voices, places, roles) = tokio::join!(
            server_choices::writable_channels(visit),
            server_choices::voice_channels(visit),
            server_choices::places(visit),
            server_choices::roles(visit),
        );
        let boosts = Boosts::load(visit, &clock, channels.clone(), None).await;
        let channels = channels.unwrap_or_default();
        let mut everywhere = channels.clone();
        everywhere.extend(voices.unwrap_or_default());
        everywhere.extend(places.unwrap_or_default().categories);

        let length_steps = LENGTH_STEPS.iter().map(|(threshold, most)| {
            json!({
                "lengthBonusThreshold": threshold,
                "lengthBonusMaxMultiplier": most,
            })
        });
        GainsTab {
            has_length_bonus: field_text(form.forms(), "lengthBonusEnabled") == ON,
            length_step: step_of(config.length_bonus_max_multiplier),
            gains: Slider {
                steps: json!(GAIN_STEPS),
                names: names("lv_gains_level"),
            },
            length: Slider {
                steps: length_steps.collect(),
                names: names("lv_length_bonus_step"),
            },
            blacklist: form
                .ids("progressionBlacklistUserIds")
                .into_iter()
                .map(|id| Choice {
                    name: answer.blacklist_names.get(&id).unwrap_or(&id).clone(),
                    id,
                })
                .collect(),
            places: with_saved(everywhere, &config.progression_blacklist_channel_ids, "#"),
            barred_places: form.ids("progressionBlacklistChannelIds"),
            barred_roles: form.ids("progressionBlacklistRoleIds"),
            roles: with_saved(
                roles.clone().unwrap_or_default(),
                &[
                    config.ignored_roles.as_slice(),
                    config.progression_blacklist_role_ids.as_slice(),
                ]
                .concat(),
                "@",
            ),
            channels: with_saved(channels, &config.ignored_channels, "#"),
            ignored_channels: form.ids("ignoredChannels"),
            ignored_roles: form.ids("ignoredRoles"),
            multipliers: multipliers(&form.multipliers(), clans, roles.as_deref()),
            boosts,
            form,
        }
    })
}

/// `given`: those of the form, saved or not. `roles`: `None` when Discord doesn't answer.
pub fn multipliers(
    given: &[RoleMultiplier],
    clans: Option<&Clans>,
    roles: Option<&[Choice]>,
) -> Multipliers {
    let winners: Vec<Multiplier> = clans
        .filter(|clans| clans.clan_reward_xp_boost)
        .into_iter()
        .flat_map(|clans| {
            clans
                .winners()
                .filter_map(move |clan| Some((clans, clan.role_id.as_ref()?)))
        })
        .map(|(clans, id)| Multiplier::of(id, clans.clan_reward_xp_boost_rate, roles))
        .collect();
    let rows: Vec<Multiplier> = given
        .iter()
        .map(|given| Multiplier::of(&given.role_id, given.times, roles))
        .collect();
    let is_taken = |id: &str| rows.iter().chain(&winners).any(|row| row.role_id == id);
    Multipliers {
        free_roles: roles
            .unwrap_or_default()
            .iter()
            .filter(|role| !is_taken(&role.id))
            .cloned()
            .collect(),
        rows,
        winners,
    }
}

/// What a form must keep, even gone from the server.
fn with_saved(choices: Vec<Choice>, saved: &[String], mark: &str) -> Vec<Choice> {
    with_missing_ids(choices, saved.iter().map(String::as_str), mark)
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

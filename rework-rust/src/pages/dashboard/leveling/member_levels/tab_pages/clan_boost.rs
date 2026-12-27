//! The XP boost of the clan that won the season.
use runique::prelude::*;

use crate::{answer::Clans, step_of};
use form_shared::settings_parts::{ON, field_text};
use guild_leveling::formulaires::LevelSteps;
use tools::{forms::form_choices::Choice, writing::translated_texts::text};

/// The field of the bonus of the clan.
const RATE: &str = "clanRewardXpBoostRate";

/// The XP boost of the clan that won the season.
#[derive(Serialize)]
pub(super) struct Boost {
    is_open: bool,
    is_on: bool,
    rate_error: String,
    rate: String,
    rate_step: &'static str,
    winners: String,
}

impl Boost {
    pub(super) fn of(clans: &Clans, roles: Option<&[Choice]>, sent: Option<&LevelSteps>) -> Self {
        let winners: Vec<String> = clans
            .winners()
            .map(|clan| {
                let role = roles
                    .unwrap_or_default()
                    .iter()
                    .find(|role| Some(&role.id) == clan.role_id.as_ref());
                let role = role.map_or_else(
                    || format!("@{}", text("lv_unknown_role_short")),
                    |role| role.name.clone(),
                );
                format!("{} ({role})", clan.name)
            })
            .collect();
        Self {
            is_open: clans.clans_enabled,
            is_on: sent.map_or(clans.clan_reward_xp_boost, |sent| {
                field_text(sent.forms(), "clanRewardXpBoost") == ON
            }),
            rate: sent.map_or_else(
                || clans.clan_reward_xp_boost_rate.to_string(),
                |sent| field_text(sent.forms(), RATE).to_string(),
            ),
            rate_error: sent
                .and_then(|sent| sent.forms().errors().remove(RATE))
                .unwrap_or_default(),
            rate_step: step_of(clans.clan_reward_xp_boost_rate),
            winners: if !winners.is_empty() {
                winners.join(", ")
            } else if clans.had_a_winner() {
                text("lv_winning_clan")
            } else {
                text("lv_waiting_first_season")
            },
        }
    }
}

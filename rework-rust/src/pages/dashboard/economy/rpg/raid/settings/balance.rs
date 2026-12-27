//! How hard the raid is for the server, what it gives, and who fights it.
use runique::prelude::*;

use super::{ASSAULTS, BOUGHT_ASSAULTS, HEALTH_BOUND, HEALTH_PER_MEMBER, PERCENT, Settings};
use crate::{
    Config, Known,
    figures::{Figure, REWARD},
    quests::GUILD,
    raid::Boss,
};
use tools::{
    forms::form_choices::SelectOption,
    writing::translated_texts::{text, text_with, without_custom_emoji},
};

/// Who the teams are.
#[derive(Serialize)]
pub(super) struct Mode {
    pub(super) id: &'static str,
    pub(super) name: String,
    pub(super) description: String,
    /// Why it can't be picked.
    pub(super) off: Option<String>,
    pub(super) is_advised: bool,
    pub(super) is_picked: bool,
}

/// Opens a raid by hand.
#[derive(Serialize)]
pub(super) struct Start {
    address: String,
    question: String,
    label: String,
    is_ready: bool,
    hint: String,
}

impl Mode {
    pub(super) fn both(config: &Config) -> [Self; 2] {
        let mode = |id, is_guilds, [name, description, off]: [&str; 3]| Self {
            id,
            name: text(name),
            description: text(description),
            off: (!config.has_teams(is_guilds)).then(|| text(off)),
            is_advised: !is_guilds,
            is_picked: config.is_by_guilds() == is_guilds,
        };
        [
            mode(
                "CLAN",
                false,
                [
                    "eco_raid_mode_clan",
                    "eco_raid_mode_clan_desc",
                    "eco_raid_mode_clan_off",
                ],
            ),
            mode(
                GUILD,
                true,
                [
                    "eco_raid_mode_guild",
                    "eco_raid_mode_guild_desc",
                    "eco_raid_mode_guild_off",
                ],
            ),
        ]
    }
}

impl Settings {
    pub(super) fn rewards(&self, currency: &str) -> [Figure; 2] {
        [
            Figure::of(
                "raidXpReward",
                "eco_raid_reward_xp",
                self.raid_xp_reward,
                REWARD,
            ),
            Figure::labelled(
                "raidCoinReward",
                text_with("eco_raid_reward_coins", &[("currency", currency)]),
                self.raid_coin_reward,
                REWARD,
            ),
        ]
    }

    pub(super) fn balance(&self) -> [Figure; 6] {
        [
            Figure::of(
                "raidHealthPerMember",
                "eco_raid_health_per_member",
                self.raid_health_per_member,
                HEALTH_PER_MEMBER,
            ),
            Figure::of(
                "raidAssaultsPerMember",
                "eco_raid_assaults",
                self.raid_assaults_per_member,
                ASSAULTS,
            ),
            Figure::of(
                "raidBoughtAssaultsMax",
                "eco_raid_bought_assaults",
                self.raid_bought_assaults_max,
                BOUGHT_ASSAULTS,
            )
            .hinted("eco_raid_bought_assaults_hint"),
            Figure::of(
                "raidHealthFloor",
                "eco_raid_health_floor",
                self.raid_health_floor,
                HEALTH_BOUND,
            ),
            Figure::of(
                "raidHealthCap",
                "eco_raid_health_cap",
                self.raid_health_cap,
                HEALTH_BOUND,
            ),
            Figure::of(
                "raidEnergyCost",
                "eco_raid_energy",
                self.raid_energy_cost,
                PERCENT,
            ),
        ]
    }
}

/// `picked`: the one of the settings, kept even when it can't be drawn anymore.
pub(super) fn boss_choices(bosses: &[Boss], picked: Option<&str>) -> Vec<SelectOption> {
    let picked = picked.filter(|name| !name.is_empty());
    let mut choices = vec![SelectOption::of(
        "",
        "eco_raid_boss_random",
        picked.is_none(),
    )];
    choices.extend(bosses.iter().filter(|boss| boss.enabled).map(|boss| {
        SelectOption {
            value: boss.name.clone(),
            label: format!("{} {}", without_custom_emoji(&boss.emoji), boss.name)
                .trim()
                .to_owned(),
            picked: Some(boss.name.as_str()) == picked,
        }
    }));
    if let Some(name) = picked.filter(|_| !choices.iter().any(|choice| choice.picked)) {
        choices.push(SelectOption {
            value: name.to_owned(),
            label: text_with("eco_raid_boss_unavailable", &[("name", name)]),
            picked: true,
        });
    }
    choices
}

impl Start {
    pub(super) fn of(is_open: bool, known: &Known) -> Self {
        let config = known.config;
        let raid = &config.raid;
        let hours = raid.raid_duration_hours.to_string();
        Self {
            address: format!("{}/raid/week/start", known.home),
            question: format!(
                "{}\n\n{}",
                text("eco_raid_start_confirm_title"),
                text_with("eco_raid_start_confirm_desc", &[("hours", &hours)])
            ),
            label: text(if is_open {
                "eco_raid_start_running"
            } else {
                "eco_raid_start"
            }),
            is_ready: config.enabled && raid.raid_enabled && !is_open,
            hint: text(if config.enabled {
                "eco_raid_start_hint"
            } else {
                "eco_paused_title"
            }),
        }
    }
}

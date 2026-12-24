//! When the raid opens, how hard it is, what it gives and where it is told.
use runique::prelude::*;

use super::Boss;
use crate::pages::dashboard::{
    economy::rpg::{
        Known,
        figures::{Figure, REWARD},
        quests::GUILD,
    },
    shared::{
        form_choices::{self, Choice, SelectOption, keeping},
        translated_texts::{text, text_with, without_custom_emoji},
    },
};

/// From the bot's `0`.
const DAYS: [&str; 7] = [
    "eco_raid_day_sunday",
    "eco_raid_day_monday",
    "eco_raid_day_tuesday",
    "eco_raid_day_wednesday",
    "eco_raid_day_thursday",
    "eco_raid_day_friday",
    "eco_raid_day_saturday",
];

/// The bot's own limits (`rpgRaidPolicy.ts`).
const HOUR: (i64, i64) = (0, 23);
const DURATION: (i64, i64) = (1, 168);
const HEALTH_PER_MEMBER: (i64, i64) = (100, 10_000_000);
const HEALTH_BOUND: (i64, i64) = (500, 2_000_000_000);
const ASSAULTS: (i64, i64) = (1, 20);
const BOUGHT_ASSAULTS: (i64, i64) = (0, 20);
const PERCENT: (i64, i64) = (0, 100);

/// Those of `/economy/config` about the raid.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings {
    raid_enabled: bool,
    /// Off, it only opens when someone starts it.
    pub(super) raid_auto_schedule: bool,
    raid_weekday: i64,
    raid_hour: i64,
    raid_duration_hours: i64,
    /// `None`: drawn among those that are on.
    raid_boss_name: Option<String>,
    raid_health_per_member: i64,
    raid_health_floor: i64,
    raid_health_cap: i64,
    raid_assaults_per_member: i64,
    raid_bought_assaults_max: i64,
    raid_energy_cost: i64,
    raid_xp_reward: i64,
    raid_coin_reward: i64,
    raid_clan_points: i64,
    raid_consolation_share: i64,
    raid_announce: String,
    raid_channel_id: Option<String>,
    raid_role_id: Option<String>,
}

#[derive(Serialize)]
pub struct SettingsForm {
    saves: String,
    is_on: bool,
    modes: [Mode; 2],
    is_by_guilds: bool,
    is_auto: bool,
    weekdays: Vec<SelectOption>,
    hour: [Figure; 1],
    duration: [Figure; 1],
    bosses: Vec<SelectOption>,
    balance: [Figure; 6],
    rewards: [Figure; 2],
    points: i64,
    are_clans_on: bool,
    are_guilds_on: bool,
    consolation: [Figure; 1],
    /// Empty while it isn't told anywhere: no one can fight it then.
    announce: String,
    channels: Vec<Choice>,
    channel: String,
    roles: Vec<Choice>,
    role: String,
    start: Start,
}

/// Who the teams are.
#[derive(Serialize)]
struct Mode {
    id: &'static str,
    name: String,
    description: String,
    /// Why it can't be picked.
    off: Option<String>,
    is_advised: bool,
    is_picked: bool,
}

/// Opens a raid by hand.
#[derive(Serialize)]
struct Start {
    address: String,
    question: String,
    label: String,
    is_ready: bool,
    hint: String,
}

impl SettingsForm {
    pub(super) async fn of(bosses: &[Boss], is_open: bool, known: &Known<'_>) -> Self {
        let config = known.config;
        let raid = &config.raid;
        let (channels, roles) = tokio::join!(
            form_choices::writable_channels(known.visit),
            form_choices::roles(known.visit),
        );
        let mode = |id, is_guilds, [name, description, off]: [&str; 3]| Mode {
            id,
            name: text(name),
            description: text(description),
            off: (!config.has_teams(is_guilds)).then(|| text(off)),
            is_advised: !is_guilds,
            is_picked: config.is_by_guilds() == is_guilds,
        };
        Self {
            saves: format!("{}/raid/save", known.home),
            is_on: raid.raid_enabled,
            modes: [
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
            ],
            is_by_guilds: config.is_by_guilds(),
            is_auto: raid.raid_auto_schedule,
            weekdays: (0..)
                .zip(DAYS)
                .map(|(day, name): (i64, _)| {
                    SelectOption::of(&day.to_string(), name, day == raid.raid_weekday)
                })
                .collect(),
            hour: [Figure::of(
                "raidHour",
                "eco_raid_hour",
                raid.raid_hour,
                HOUR,
            )],
            duration: [Figure::of(
                "raidDurationHours",
                "eco_raid_duration",
                raid.raid_duration_hours,
                DURATION,
            )
            .hinted("eco_raid_window_hint")],
            bosses: boss_choices(bosses, raid.raid_boss_name.as_deref()),
            balance: raid.balance(),
            rewards: [
                Figure::of(
                    "raidXpReward",
                    "eco_raid_reward_xp",
                    raid.raid_xp_reward,
                    REWARD,
                ),
                Figure::labelled(
                    "raidCoinReward",
                    text_with(
                        "eco_raid_reward_coins",
                        &[("currency", &config.currency_name)],
                    ),
                    raid.raid_coin_reward,
                    REWARD,
                ),
            ],
            points: raid.raid_clan_points,
            are_clans_on: config.clans_enabled,
            are_guilds_on: config.guilds_enabled,
            consolation: [Figure::of(
                "raidConsolationShare",
                "eco_raid_consolation",
                raid.raid_consolation_share,
                PERCENT,
            )
            .hinted("eco_raid_consolation_hint")],
            announce: if raid.raid_announce == "NONE" {
                String::new()
            } else {
                raid.raid_announce.clone()
            },
            channels: keeping(channels.unwrap_or_default(), &[&raid.raid_channel_id], "#"),
            channel: raid.raid_channel_id.clone().unwrap_or_default(),
            roles: keeping(roles.unwrap_or_default(), &[&raid.raid_role_id], "@"),
            role: raid.raid_role_id.clone().unwrap_or_default(),
            start: Start::of(is_open, known),
        }
    }
}

impl Settings {
    fn balance(&self) -> [Figure; 6] {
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
fn boss_choices(bosses: &[Boss], picked: Option<&str>) -> Vec<SelectOption> {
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
    fn of(is_open: bool, known: &Known) -> Self {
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

//! When the raid opens, how hard it is, what it gives and where it is told.
mod balance;

use runique::prelude::*;

use super::Read;
use crate::{Known, figures::Figure};
use balance::{Mode, Start, boss_choices};
use tools::forms::form_choices::{Choice, SelectOption, with_missing_ids};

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
pub struct SettingsForm<'a> {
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
    announce: &'a str,
    channels: Vec<Choice>,
    channel: &'a str,
    roles: Vec<Choice>,
    role: &'a str,
    start: Start,
}

impl<'a> SettingsForm<'a> {
    pub(super) fn of(read: &Read, is_open: bool, known: &Known<'a>) -> Self {
        let config = known.config;
        let raid = &config.raid;
        let channel = raid.raid_channel_id.as_deref();
        let role = raid.raid_role_id.as_deref();
        Self {
            saves: format!("{}/raid/save", known.home),
            is_on: raid.raid_enabled,
            modes: Mode::both(config),
            is_by_guilds: config.is_by_guilds(),
            is_auto: raid.raid_auto_schedule,
            weekdays: weekdays(raid.raid_weekday),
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
            bosses: boss_choices(&read.answer.bosses, raid.raid_boss_name.as_deref()),
            balance: raid.balance(),
            rewards: raid.rewards(&config.currency_name),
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
            announce: match raid.raid_announce.as_str() {
                "NONE" => "",
                announce => announce,
            },
            channels: with_missing_ids(read.channels.clone(), channel.into_iter(), "#"),
            channel: channel.unwrap_or_default(),
            roles: with_missing_ids(read.roles.clone(), role.into_iter(), "@"),
            role: role.unwrap_or_default(),
            start: Start::of(is_open, known),
        }
    }
}

fn weekdays(picked: i64) -> Vec<SelectOption> {
    (0..)
        .zip(DAYS)
        .map(|(day, name): (i64, _)| SelectOption::of(&day.to_string(), name, day == picked))
        .collect()
}

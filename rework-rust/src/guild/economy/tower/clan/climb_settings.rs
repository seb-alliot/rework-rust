//! The settings of the climb, as saved.
use std::ops::RangeInclusive;

use runique::chrono::{Datelike, Days, NaiveDate};
use runique::chrono_tz::Tz;
use runique::prelude::{Serialize, *};

use crate::{
    formulaires::towers::{
        clan_tower::{
            DURATION, HOUR, LONGEST_NAME, MILESTONE, PODIUM_POINTS, POINTS, SATURDAY, USUAL_HOUR,
            USUAL_MILESTONES, USUAL_NAME, USUAL_PODIUM, WEEKDAY, channel, go_up,
        },
        tower_settings::behavior_after_last_floor,
    },
    tower::{
        floors::{self, Floor},
        settings::number_within,
    },
};
use base_database::db::now;
use base_scheduling::calendar::instant_of;
use base_writing::sent_values::cut_text;
use entities_games::rpg_clan_tower_config::Model;

/// The settings of the tower, read again as the bot reads them
/// (`rpgClanTowerPolicy.ts`).
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Settings<'a> {
    pub enabled: bool,
    pub name: &'a str,
    pub floors_after: &'static str,
    pub generated_fog: bool,
    pub weekday: i32,
    pub hour: i32,
    pub duration_hours: i32,
    pub points_per_floor: i32,
    pub podium_points: [i32; 3],
    /// The floors a clan climbs together to earn each bonus.
    pub milestones: [i32; 3],
    pub announce_channel_id: Option<&'a str>,
    pub floors: Vec<Floor>,
}

/// The first three numbers of `written` within `limits`, 0 for a missing one.
fn three(written: Option<&Vec<i32>>, limits: RangeInclusive<i32>) -> [i32; 3] {
    let written = written.map(Vec::as_slice).unwrap_or_default();
    [0, 1, 2].map(|at| {
        let number = written.get(at).copied();
        number.map_or(0, |number| number_within(number, limits.clone()))
    })
}

/// Milestones that don't go up are refused as a whole.
pub(super) fn milestones(written: Option<&Vec<i32>>) -> [i32; 3] {
    let milestones = three(written, MILESTONE);
    if go_up(milestones) {
        milestones
    } else {
        USUAL_MILESTONES
    }
}

impl<'a> Settings<'a> {
    pub(crate) fn of(tower: Option<&'a Model>) -> Self {
        let Some(tower) = tower else {
            return Self {
                enabled: false,
                name: USUAL_NAME,
                floors_after: behavior_after_last_floor(""),
                generated_fog: true,
                weekday: SATURDAY,
                hour: USUAL_HOUR,
                duration_hours: 48,
                points_per_floor: 10,
                podium_points: USUAL_PODIUM,
                milestones: USUAL_MILESTONES,
                announce_channel_id: None,
                floors: Vec::new(),
            };
        };
        let name = cut_text(tower.name.trim(), LONGEST_NAME);
        let drawn = tower.layouts.as_array().map(Vec::as_slice);
        Self {
            enabled: tower.enabled,
            name: if name.is_empty() { USUAL_NAME } else { name },
            floors_after: behavior_after_last_floor(&tower.floors_after),
            generated_fog: tower.generated_fog,
            weekday: number_within(tower.weekday, WEEKDAY),
            hour: number_within(tower.hour, HOUR),
            duration_hours: number_within(tower.duration_hours, DURATION),
            points_per_floor: number_within(tower.points_per_floor, POINTS),
            podium_points: three(tower.podium_points.as_ref(), PODIUM_POINTS),
            milestones: milestones(tower.milestones.as_ref()),
            announce_channel_id: tower.announce_channel_id.as_deref().and_then(channel),
            floors: floors::read(drawn.unwrap_or_default()),
        }
    }

    /// When the next climb opens, at the hour of the server's time zone.
    pub(super) fn next_opening(&self, zone: Tz) -> NaiveDateTime {
        let now = now();
        let today = now.and_utc().with_timezone(&zone).date_naive();
        let weekday = today.weekday().num_days_from_sunday() as i32;
        let days = (self.weekday - weekday).rem_euclid(7).unsigned_abs();
        let opening = |day: NaiveDate| instant_of(zone, day, self.hour);
        let day = today + Days::new(u64::from(days));
        let soonest = opening(day);
        // Today's hour may have gone by.
        if soonest > now {
            soonest
        } else {
            opening(day + Days::new(7))
        }
    }
}

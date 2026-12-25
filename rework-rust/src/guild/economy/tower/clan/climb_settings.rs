//! The settings of the climb, as saved.
use std::ops::RangeInclusive;

use chrono::{Datelike, Days, NaiveDate};
use chrono_tz::Tz;
use runique::prelude::{
    serde_json::{Value, json},
    *,
};

use crate::{
    formulaires::towers::{
        clan_tower::{
            DURATION, HOUR, LONGEST_NAME, MILESTONE, PODIUM_POINTS, POINTS, SATURDAY, USUAL_HOUR,
            USUAL_MILESTONES, USUAL_NAME, USUAL_PODIUM, WEEKDAY, channel, go_up,
        },
        tower_settings::behavior_after_last_floor,
    },
    tower::floors,
};
use base_database::db::now;
use base_writing::sent_values::cut_text;
use entities_games::rpg_clan_tower_config::Model;
use guild_analytics::kept::report_schedules::instant_of;

fn number_within(number: i32, limits: RangeInclusive<i32>) -> i32 {
    Ord::clamp(number, *limits.start(), *limits.end())
}

/// The settings of the tower, read again as the bot reads them
/// (`rpgClanTowerPolicy.ts`).
pub(crate) struct Settings {
    weekday: i32,
    hour: i32,
    /// The floors a clan climbs together to earn each bonus.
    pub(super) milestones: [i32; 3],
    pub(crate) shown: Value,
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

impl Settings {
    pub(crate) fn of(tower: Option<&Model>) -> Self {
        let Some(tower) = tower else {
            return Self {
                weekday: SATURDAY,
                hour: USUAL_HOUR,
                milestones: USUAL_MILESTONES,
                shown: json!({
                    "enabled": false,
                    "name": USUAL_NAME,
                    "floorsAfter": behavior_after_last_floor(""),
                    "generatedFog": true,
                    "weekday": SATURDAY,
                    "hour": USUAL_HOUR,
                    "durationHours": 48,
                    "pointsPerFloor": 10,
                    "podiumPoints": USUAL_PODIUM,
                    "milestones": USUAL_MILESTONES,
                    "announceChannelId": null,
                    "floors": [],
                }),
            };
        };
        let name = cut_text(tower.name.trim(), LONGEST_NAME);
        let channel_id = tower.announce_channel_id.as_deref().and_then(channel);
        let weekday = number_within(tower.weekday, WEEKDAY);
        let hour = number_within(tower.hour, HOUR);
        let milestones = milestones(tower.milestones.as_ref());
        let drawn = floors::read(&tower.layouts);
        Self {
            weekday,
            hour,
            milestones,
            shown: json!({
                "enabled": tower.enabled,
                "name": if name.is_empty() { USUAL_NAME } else { name },
                "floorsAfter": behavior_after_last_floor(&tower.floors_after),
                "generatedFog": tower.generated_fog,
                "weekday": weekday,
                "hour": hour,
                "durationHours": number_within(tower.duration_hours, DURATION),
                "pointsPerFloor": number_within(tower.points_per_floor, POINTS),
                "podiumPoints": three(tower.podium_points.as_ref(), PODIUM_POINTS),
                "milestones": milestones,
                "announceChannelId": channel_id,
                "floors": floors::floors_as_json(&drawn),
            }),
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

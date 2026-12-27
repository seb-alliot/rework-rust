//! What `TowerSettings` sends of the tower of the clans, a table of its own:
//! `POST /api/dashboard/guilds/{guild_id}/economy/tower/clan`
//! (`guild::economy::tower::clan_changes::save_clan_tower`).
use std::ops::RangeInclusive;

use runique::prelude::{serde_json::Value, *};

use super::tower_settings::behavior_after_last_floor;
use crate::tower::clan::Settings;
use base_writing::sent_values::{clamped, cut_text};
use entities_games::rpg_clan_tower_config::ActiveModel;

pub const USUAL_NAME: &str = "Tour de clan";
pub const LONGEST_NAME: usize = 40;
pub const PODIUM: usize = 3;
pub const USUAL_PODIUM: [i32; PODIUM] = [150, 100, 50];
pub const USUAL_MILESTONES: [i32; 3] = [10, 25, 50];
pub const SATURDAY: i32 = 6;
pub const USUAL_HOUR: i32 = 18;

pub const WEEKDAY: RangeInclusive<i32> = 0..=6;
pub const HOUR: RangeInclusive<i32> = 0..=23;
pub const DURATION: RangeInclusive<i32> = 24..=96;
pub const POINTS: RangeInclusive<i32> = 0..=1000;
pub const PODIUM_POINTS: RangeInclusive<i32> = 0..=100_000;
pub const MILESTONE: RangeInclusive<i32> = 1..=10_000;

/// The settings in place, `before` as the page reads them, with what it sends: one it
/// leaves out, or that can't be read, stays. `None` when the milestones don't go up, as they
/// would otherwise seem to be saved.
pub(crate) fn read(sent: &Value, before: &Settings<'_>) -> Option<ActiveModel> {
    let field = |key: &str| sent.get(key);
    let words = |key: &str| field(key).and_then(Value::as_str);
    let whole = |key: &str, limits, before| Set(clamped(field(key), limits, before));
    let is_on =
        |key: &str, before: bool| Set(field(key).and_then(Value::as_bool).unwrap_or(before));
    let each = |list: &[Value], limits: RangeInclusive<i32>| {
        [0, 1, 2].map(|at| clamped(list.get(at), limits.clone(), 0))
    };

    let milestones = match field("milestones") {
        None => before.milestones,
        Some(sent) => {
            let sent = sent.as_array().filter(|sent| sent.len() == 3)?;
            Some(each(sent, MILESTONE)).filter(|sent| go_up(*sent))?
        }
    };
    let podium = field("podiumPoints").and_then(Value::as_array);
    let podium = podium.map_or(before.podium_points, |sent| each(sent, PODIUM_POINTS));
    let name = cut_text(words("name").unwrap_or(before.name).trim(), LONGEST_NAME);
    let name = if name.is_empty() { USUAL_NAME } else { name };
    let floors_after = words("floorsAfter")
        .filter(|sent| behavior_after_last_floor(sent) == *sent)
        .unwrap_or(before.floors_after);
    let channel_id = match field("announceChannelId") {
        Some(sent) => sent.as_str().and_then(channel),
        None => before.announce_channel_id,
    };
    Some(ActiveModel {
        enabled: is_on("enabled", before.enabled),
        name: Set(name.to_string()),
        floors_after: Set(floors_after.to_string()),
        generated_fog: is_on("generatedFog", before.generated_fog),
        weekday: whole("weekday", WEEKDAY, before.weekday),
        hour: whole("hour", HOUR, before.hour),
        duration_hours: whole("durationHours", DURATION, before.duration_hours),
        points_per_floor: whole("pointsPerFloor", POINTS, before.points_per_floor),
        podium_points: Set(Some(podium.to_vec())),
        milestones: Set(Some(milestones.to_vec())),
        announce_channel_id: Set(channel_id.map(str::to_string)),
        ..Default::default()
    })
}

pub fn go_up(milestones: [i32; 3]) -> bool {
    milestones[0] > 0 && milestones.is_sorted_by(|a, b| a < b)
}

pub fn channel(written: &str) -> Option<&str> {
    let is_one =
        (5..=25).contains(&written.len()) && written.bytes().all(|byte| byte.is_ascii_digit());
    is_one.then_some(written)
}

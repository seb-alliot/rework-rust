//! What `TowerSettings` sends of the tower of the clans, a table of its own:
//! `POST /api/dashboard/guilds/{guild_id}/economy/tower/clan`
//! (`guild::economy::tower::clan_changes::save_clan_tower`).
use std::ops::RangeInclusive;

use runique::prelude::{serde_json::Value, *};

use super::tower_settings::behavior_after_last_floor;
use base::common::web::sent_values::{clamped, cut_text};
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
pub fn read(sent: &Value, before: &Value) -> Option<ActiveModel> {
    let field = |key: &str| sent.get(key);
    let words = |key: &str| {
        let word = field(key).and_then(Value::as_str);
        word.or(before[key].as_str()).unwrap_or_default()
    };
    let whole = |key: &str, limits| {
        let before = before[key].as_i64().unwrap_or_default();
        clamped(field(key), limits, before as i32)
    };
    let is_on = |key: &str| {
        let before = before[key].as_bool();
        Set(field(key).and_then(Value::as_bool).or(before) == Some(true))
    };
    let each = |list: &[Value], limits: RangeInclusive<i32>| {
        [0, 1, 2].map(|at| clamped(list.get(at), limits.clone(), 0))
    };

    let milestones = match field("milestones") {
        None => {
            let kept = before["milestones"].as_array();
            each(kept.map(Vec::as_slice).unwrap_or_default(), MILESTONE)
        }
        Some(sent) => {
            let sent = sent.as_array().filter(|sent| sent.len() == 3)?;
            Some(each(sent, MILESTONE)).filter(|sent| go_up(*sent))?
        }
    };
    let podium = field("podiumPoints").and_then(Value::as_array);
    let podium = podium.or(before["podiumPoints"].as_array());
    let podium = podium.map(Vec::as_slice).unwrap_or_default();
    let name = cut_text(words("name").trim(), LONGEST_NAME);
    let name = if name.is_empty() { USUAL_NAME } else { name };
    let floors_after = field("floorsAfter")
        .and_then(Value::as_str)
        .filter(|sent| behavior_after_last_floor(sent) == *sent);
    let floors_after = floors_after.or(before["floorsAfter"].as_str());
    let channel_id = field("announceChannelId").unwrap_or(&before["announceChannelId"]);
    Some(ActiveModel {
        enabled: is_on("enabled"),
        name: Set(name.to_string()),
        floors_after: Set(behavior_after_last_floor(floors_after.unwrap_or_default()).to_string()),
        generated_fog: is_on("generatedFog"),
        weekday: Set(whole("weekday", WEEKDAY)),
        hour: Set(whole("hour", HOUR)),
        duration_hours: Set(whole("durationHours", DURATION)),
        points_per_floor: Set(whole("pointsPerFloor", POINTS)),
        podium_points: Set(Some(each(podium, PODIUM_POINTS).to_vec())),
        milestones: Set(Some(milestones.to_vec())),
        announce_channel_id: Set(channel_id.as_str().and_then(channel).map(str::to_string)),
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

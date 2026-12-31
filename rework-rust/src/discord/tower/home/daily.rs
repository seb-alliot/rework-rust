//! The climb of the day as it is announced: the mood and the curse everybody has, and the
//! days the player played in a row.
use runique::prelude::NaiveDate;

use super::look::TowerLook;
use crate::climb::names::TowerNames;
use discord_game_screens::Seat;
use entities_games::rpg_tower_profile::Model as Climber;
use guild_progression::players::Playing;
use guild_rpg::{
    chance::js_numbers::rounded,
    tower::numbers::daily::{challenge, streak_bonus},
};

pub(crate) fn lines(seat: &Seat<'_>, climber: &Climber, day: NaiveDate) -> Vec<String> {
    let today = day.to_string();
    let (mood, curse) = challenge(seat.guild_id(), &today);
    let last = climber.daily_last_key.as_deref();
    let is_played = last == Some(today.as_str());
    let yesterday = day.pred_opt().map(|day| day.to_string());
    let is_alive = is_played || (last.is_some() && last == yesterday.as_deref());
    let days = if is_alive { climber.daily_streak } else { 0 };
    // Not played yet today: the bonus is the one today will bring.
    let next = if is_played { days } else { days + 1 };
    let bonus = rounded(streak_bonus(next) * 100.0);
    let announced = seat.told(
        "tower_daily_challenge",
        &[("modifier", &seat.mood(mood)), ("heat", &seat.heat(curse))],
    );
    let (mood, curse) = (seat.mood_about(mood), seat.heat_about(curse));
    let streak = seat.told("tower_daily_streak", &[("days", &days), ("bonus", &bonus)]);
    vec![
        format!("{} {announced}", seat.icon("rpgDaily")),
        format!("-# {mood} · {curse}"),
        format!("-# {streak}"),
    ]
}

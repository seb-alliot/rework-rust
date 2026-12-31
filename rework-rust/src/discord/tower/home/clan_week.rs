//! What the clan of the player won so far in the tower of the clans.
use discord_game_screens::Seat;
use guild_economy::tower::climbs::clan_week::ClanWeek;

use super::look::TowerLook;

/// The floors the clan climbed in all, what they give at the entrance, and the next
/// milestone.
pub fn milestones(seat: &Seat<'_>, week: &ClanWeek) -> String {
    let bonus = week.bonus;
    let gifts = [
        ("tower_clan_bonus_potions", "count", bonus.potions),
        ("tower_clan_bonus_health", "percent", bonus.health_percent),
        ("tower_clan_bonus_attack", "percent", bonus.attack_percent),
    ];
    let gifts = gifts.into_iter().filter(|(_, _, gift)| *gift > 0);
    let gifts: Vec<String> = gifts
        .map(|(text, name, gift)| seat.told(text, &[(name, &gift)]))
        .collect();
    let mut parts = vec![
        seat.told("tower_clan_total", &[("floors", &week.total_floors)]),
        if gifts.is_empty() {
            seat.said("tower_clan_bonus_none")
        } else {
            seat.told("tower_clan_bonus", &[("bonus", &gifts.join(", "))])
        },
    ];
    if let Some(next) = bonus.next {
        parts.push(seat.told("tower_clan_next_milestone", &[("floors", &next)]));
    }
    parts.join(" · ")
}

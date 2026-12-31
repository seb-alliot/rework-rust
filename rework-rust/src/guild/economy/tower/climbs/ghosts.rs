//! Those who fell in a plain climb: their best piece waits in the room for the first who
//! wins it.
use runique::{
    chrono::TimeDelta,
    prelude::{serde_json::Value, *},
};

use super::Mode;
use base_database::db::now;
use entities_games::rpg_tower_run::{Column, Entity};
use guild_progression::players::Playing;
use guild_rpg::tower::{
    choices::Rarity,
    engine::state::{ClimbState, Ghost},
    numbers::gear::{Gear, GearSet},
};

const LASTS: TimeDelta = TimeDelta::days(7);
/// They stay a surprise.
const MOST_ON_A_FLOOR: usize = 2;
const READ: u64 = 10;

/// The best piece worn: the rarest, then the one with the best numbers.
pub(super) fn best_piece(worn: &GearSet) -> Option<&Gear> {
    let worth = |piece: &Gear| {
        let rank = Rarity::ALL
            .iter()
            .position(|rarity| *rarity == piece.rarity);
        let numbers = piece.attack + piece.defense + piece.speed + piece.max_health;
        rank.unwrap_or(0) as f64 * 10_000.0 + numbers
    };
    // The first of two equals.
    worn.worn().reduce(|best, piece| {
        if worth(piece) > worth(best) {
            piece
        } else {
            best
        }
    })
}

/// Puts on the floor just reached those who fell on the same one.
pub(super) async fn put(player: &impl Playing, climb: &mut ClimbState) -> Result<(), DbErr> {
    let Some(place) = &mut climb.map else {
        return Ok(());
    };
    let fallen = search!(Entity =>
        GuildId eq player.data_id(), Mode eq Mode::Classic.name(), Status eq "DEAD",
        DeathFloorKey eq place.layout.print(), GhostClaimedBy isnull, GhostGear not_null,
        UserId ne player.user_id(), EndedAt gte now() - LASTS, desc EndedAt)
    .into_select()
    .select_only()
    .columns([
        Column::Id,
        Column::UserId,
        Column::DeathRoom,
        Column::GhostGear,
    ])
    .limit(READ)
    .into_tuple::<(String, String, Option<String>, Value)>()
    .all(player.db())
    .await?;
    let mut ghosts: Vec<Ghost> = Vec::new();
    for (run_id, user_id, room_id, gear) in fallen {
        if ghosts.len() >= MOST_ON_A_FLOOR {
            break;
        }
        let Some(room_id) = room_id.filter(|id| {
            place.layout.room(id).is_some()
                && !place.cleared.contains(id)
                && ghosts.iter().all(|ghost| ghost.room_id != *id)
        }) else {
            continue;
        };
        match serde_json::from_value::<Gear>(gear) {
            Ok(gear) => ghosts.push(Ghost {
                room_id,
                user_id,
                run_id,
                gear,
            }),
            Err(error) => tracing::warn!(%error, run_id, "équipement de fantôme illisible"),
        }
    }
    place.ghosts = ghosts;
    Ok(())
}

//! The floors of the Tower: a grid of rooms, two rooms touching by a side
//! being linked (`rpgTowerMap.ts`). The drawings are checked where they are
//! saved, in `guild_economy`; those read here are taken as they are.
mod climb;
mod floor;
mod generated;
mod patrol;
mod ways;

pub use climb::{Card, cards, drawn_floors, floor_at, played_card};
pub use floor::{Floor, Room, room_id};
pub use generated::floor_seed;
pub use patrol::{may_wander_into, wander_zone};
pub use ways::{Direction, Locks, Neighbor, Squares};

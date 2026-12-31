//! Going on: to the next screen, to the next room, to the next floor.
use super::{
    notices::{Climbed, LockKind, LockProgress, Notice},
    play::Play,
    state::Phase,
};
use crate::{
    chance::js_numbers::rounded,
    tower::{
        choices::{Perk, RoomKind},
        numbers::{blessings::offered, shards::floor_shards},
    },
};

/// The shards each curse chosen at the start adds, then those of a relic.
pub const HEAT_SHARDS: f64 = 0.25;
const SEEKER_SHARDS: f64 = 0.2;

impl Play<'_> {
    fn shard_bonus(&self) -> f64 {
        let seeker = if self.has_perk(Perk::ShardSeeker) {
            1.0 + SEEKER_SHARDS
        } else {
            1.0
        };
        let curses = i32::try_from(self.state.heat.len()).unwrap_or(0);
        seeker * (1.0 + HEAT_SHARDS * f64::from(curses))
    }

    /// The next screen: the loot, a merchant still open, a blessing, then the
    /// ways out.
    pub fn advance(&mut self) {
        let state = &mut self.state;
        state.encounter = None;
        if state.pending_loot.is_some() {
            state.phase = Phase::Loot;
            return;
        }
        if !state.merchant.is_empty() {
            state.phase = Phase::Merchant;
            return;
        }
        if state.blessing_due {
            let most = self.rules.max_blessings;
            let choices = offered(&state.blessings, most, &mut self.luck);
            if !choices.is_empty() {
                state.phase = Phase::Blessing;
                state.blessing_choices = choices;
                return;
            }
            state.blessing_due = false;
        }
        state.phase = Phase::Doors;
        match &state.map {
            Some(place) if !place.entry_choices.is_empty() => {
                state.phase = Phase::Entry;
                state.moves = Vec::new();
            }
            Some(place) => {
                state.doors = Vec::new();
                state.moves = place.moves();
            }
            None => {
                state.set_doors(self.floor, self.rules.boss_every, &mut self.luck);
                state.moves = Vec::new();
            }
        }
    }

    /// A step is done. Without any map each door is a floor; on a map each
    /// room makes the climb deeper, but only the exit leads to the next floor.
    pub fn progress(&mut self, closes_floor: bool, is_guarded: bool) {
        let bonus = self.shard_bonus();
        let every = self.rules.blessing_every;
        let plain = self.rules.shards_per_floor;
        let Some(place) = &mut self.state.map else {
            let shards = floor_shards(self.floor, plain, closes_floor);
            self.state.shards += rounded(shards * bonus);
            self.state.floors_cleared += 1;
            if self.floor.checked_rem(every) == Some(0) {
                self.state.blessing_due = true;
            }
            self.floor += 1;
            return;
        };
        place.depth = Some(place.depth.unwrap_or(self.floor) + 1);
        if !closes_floor {
            let each = self.rules.shards_per_room;
            if each > 0 {
                self.state.shards += rounded(f64::from(each) * bonus);
            }
            return;
        }
        self.state.shards += rounded(floor_shards(self.floor, plain, is_guarded) * bonus);
        self.state.floors_cleared += 1;
        if self.state.floors_cleared.checked_rem(every) == Some(0) {
            self.state.blessing_due = true;
        }
        self.floor += 1;
    }

    pub fn clear_room(&mut self) {
        if let Some(place) = &mut self.state.map {
            place.clear();
        }
    }

    /// The room is done, and doesn't close the floor.
    pub fn leave_room(&mut self) {
        self.clear_room();
        self.progress(false, false);
        self.advance();
    }

    /// The exit is crossed: the next floor is reached, and leaving now keeps
    /// every shard.
    pub fn leave_floor(&mut self, is_guarded: bool) -> Option<Climbed> {
        self.progress(true, is_guarded);
        self.clear_room();
        let climbed = self.climb();
        self.state.safe_leave = true;
        climbed
    }

    /// Lands on the floor just reached.
    fn climb(&mut self) -> Option<Climbed> {
        let floor = self.floor;
        let place = self.state.map.as_mut()?;
        let drawings = self.around.drawings;
        let next = self.rules.floor_at(drawings, floor, self.state.seed);
        next.start()?;
        // From the level reached, its ceiling included: no sudden jump.
        place.floor_base = Some(place.level(floor));
        place.floor_start = Some(place.depth.unwrap_or(floor));
        place.prev = None;
        if let Some(keys) = &mut self.state.floor_keys {
            keys.push(next.print());
        }
        let name = next.name.clone();
        place.layout = next;
        place.land(&mut self.luck);
        // Those of the new floor are read by the caller.
        place.ghosts = Vec::new();
        place.prepare(&mut self.luck);
        // The mercenary was paid for one floor.
        self.state.has_ally = false;
        Some(Climbed { floor, name })
    }

    /// Crosses an exit nobody holds.
    pub fn go_up(&mut self, exit: RoomKind, is_conquered: bool) {
        let climbed = self.leave_floor(false);
        self.state.notice = Some(Notice::Exit {
            exit,
            climbed,
            is_conquered,
        });
        self.advance();
    }

    /// Back to the room the player came from.
    pub fn step_back(&mut self) {
        let Some(place) = &mut self.state.map else {
            return;
        };
        let known = place.prev.as_deref();
        let known = known.and_then(|id| place.layout.room(id));
        if let Some(room) = known.or_else(|| place.layout.start()) {
            place.pos = room.id.clone();
        }
    }

    /// How far the exit is from being opened, when this room held a part of
    /// what opens it.
    pub fn lock_progress(&self) -> Option<LockProgress> {
        let place = self.state.map.as_ref()?;
        let room = place.layout.room(&place.pos)?;
        let locks = place.layout.locks(&place.cleared);
        if room.has_key {
            return Some(LockProgress {
                kind: LockKind::Key,
                done: locks.keys_found,
                needed: locks.keys_needed,
            });
        }
        (room.kind == RoomKind::Seal).then_some(LockProgress {
            kind: LockKind::Seal,
            done: locks.seals_lit,
            needed: locks.seals_needed,
        })
    }
}

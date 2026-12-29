//! The wandering monsters: one step after each step of the player.
use super::{
    notices::Notice,
    opponents::{Opponent, Power},
    play::Play,
    state::Wanderer,
};
use crate::tower::{
    choices::{FoeRank, Mood},
    map::{Direction, may_wander_into, wander_zone},
};

impl Play<'_> {
    /// Moves each of them within its zone. Gives the one that found the
    /// player.
    pub fn move_wanderers(&mut self) -> Option<Wanderer> {
        // A night without any moon: they go twice as fast.
        let steps = if self.mood() == Mood::Moonless { 2 } else { 1 };
        let place = self.state.map.as_mut()?;
        let squares = place.layout.squares();
        for _ in 0..steps {
            let mut caught = None;
            for index in 0..place.wanderers.len() {
                let wanderer = &place.wanderers[index];
                let zone = wander_zone(&place.layout, &squares, &wanderer.lair, wanderer.radius);
                let is_taken = |id: &str| {
                    let others = place.wanderers.iter().enumerate();
                    let mut others = others.filter(|(other, _)| *other != index);
                    others.any(|(_, other)| other.pos == id)
                };
                // Staying is a choice like any other: it prowls.
                let mut choices = vec![wanderer.pos.clone()];
                for near in place.layout.neighbors(&wanderer.pos, &squares) {
                    let room = near.room;
                    let may_enter = room.id == place.pos || may_wander_into(room, &place.cleared);
                    if near.direction != Direction::Warp
                        && zone.contains_key(room.id.as_str())
                        && may_enter
                        && !is_taken(&room.id)
                    {
                        choices.push(room.id.clone());
                    }
                }
                let next = self.luck.pick(&choices).cloned().unwrap_or_default();
                let found = next == place.pos;
                place.wanderers[index].pos = next;
                if found && caught.is_none() {
                    caught = Some(index);
                }
            }
            if let Some(index) = caught {
                return place.wanderers.get(index).cloned();
            }
        }
        None
    }

    /// A wandering monster attacks, with the settings of its lair.
    pub fn meet_wanderer(&mut self, level: i32, wanderer: &Wanderer) {
        let place = self.state.map.as_ref();
        let lair = place.and_then(|place| place.layout.room(&wanderer.lair));
        let info = place.and_then(|place| place.rooms.get(&wanderer.lair));
        let opponent = Opponent {
            rank: FoeRank::Elite,
            name: lair.and_then(|room| room.foe.clone()),
            info: info.cloned(),
            power: lair.map_or(Power::PLAIN, Power::of),
        };
        self.meet(level, opponent).wanderer = Some(wanderer.lair.clone());
        let before = self.state.notice.take().map(Box::new);
        self.state.notice = Some(Notice::Wanderer { before });
    }
}

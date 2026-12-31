//! Going into a room, or behind a door.
use super::{
    Refusal,
    notices::Notice,
    opponents::{Opponent, Power},
    play::Play,
    state::{Phase, TrialProgress},
};
use crate::tower::{
    choices::{EventId, FoeRank, Mood, RoomKind},
    map::Room,
};

const MIMIC: &str = "Mimique";

const AMBUSH: f64 = 0.08;
/// What crossing a burning room takes.
const BURN: f64 = 0.03;

const MOONLESS_BOUNTY: f64 = 1.5;

impl Play<'_> {
    pub fn go_on(&mut self, choice: usize) -> Result<(), Refusal> {
        // The safety of a floor just left ends with the next step.
        self.state.safe_leave = false;
        if self.state.map.is_some() {
            self.walk(choice)
        } else {
            self.open_door(choice)
        }
    }

    fn walk(&mut self, choice: usize) -> Result<(), Refusal> {
        let level = self.level();
        let target = self.state.moves.get(choice).ok_or(Refusal::BadChoice)?;
        let target = target.room_id.clone();
        if let Some(place) = &mut self.state.map {
            place.steps += 1;
        }
        self.change_weather(&target);
        // A wandering monster is there: it is the one that is found.
        let place = self.state.map.as_mut().ok_or(Refusal::WrongPhase)?;
        let mut wanderers = place.wanderers.iter();
        let lurking = wanderers.find(|wanderer| wanderer.pos == target);
        if let Some(lurking) = lurking.cloned() {
            place.prev = Some(std::mem::replace(&mut place.pos, target));
            self.meet_wanderer(level, &lurking);
            return Ok(());
        }
        let floor = self.floor;
        self.enter(&target, level)?;
        // Nothing holds the player back: the wanderers take their step.
        if self.state.phase == Phase::Doors && self.floor == floor {
            match self.move_wanderers() {
                Some(caught) => self.meet_wanderer(level, &caught),
                None => self.offer_moves(),
            }
        }
        Ok(())
    }

    fn offer_moves(&mut self) {
        if let Some(place) = &self.state.map {
            self.state.moves = place.moves();
        }
    }

    /// Goes into a room and settles it. One already done is crossed for free:
    /// that is how one gets out of a dead end.
    fn enter(&mut self, target: &str, level: i32) -> Result<(), Refusal> {
        let mood = self.mood();
        let place = self.state.map.as_mut().ok_or(Refusal::WrongPhase)?;
        let room = place.layout.room(target).ok_or(Refusal::BadChoice)?.clone();
        let is_conquered = room.kind.is_exit() && place.conquered.contains(&room.id);
        // A sealed exit refuses before the player steps in.
        if !is_conquered && place.layout.locks(&place.cleared).hold(room.kind) {
            return Err(if room.kind == RoomKind::Stairs {
                Refusal::StairsLocked
            } else {
                Refusal::GateLocked
            });
        }
        place.prev = Some(std::mem::replace(&mut place.pos, room.id.clone()));
        let is_done = place.cleared.contains(&room.id);
        let burns = mood == Mood::Burning
            && match &place.fire {
                Some(fire) => fire.contains(&room.id),
                None => !is_done,
            };
        if is_conquered {
            self.go_up(room.kind, true);
            return Ok(());
        }
        if burns {
            self.state.burned = self.wound(BURN);
        }
        if is_done {
            self.advance();
            return Ok(());
        }
        self.settle(&room, level);
        Ok(())
    }

    /// What a room met for the first time does.
    fn settle(&mut self, room: &Room, level: i32) {
        use RoomKind::*;
        match room.kind {
            Monster | Elite | Boss | Seal | Mimic | Prisoner => self.meet_in(room, level),
            Ambush => self.fall_in_ambush(room, level),
            Trial => self.start_trial(room, level),
            Collapse => self.try_falling_stairs(room, level),
            Stairs | Gate | Exit => self.go_up(room.kind, false),
            Merchant => {
                self.open_stall(level, &room.offers, f64::from(room.price_percent));
            }
            Mentor => self.find_mentor(),
            Mercenary => self.state.phase = Phase::Mercenary,
            Toll => self.state.phase = Phase::Toll,
            Oracle => self.state.phase = Phase::Oracle,
            Fountain => self.state.phase = Phase::Fountain,
            Event => {
                let event = self.known_event(&room.id);
                self.start_event(event);
            }
            Trap => {
                self.spring_trap(level);
                self.leave_room();
            }
            Chest => {
                let gold = self.open_chest(room.chest, level);
                self.clear_room();
                let lock = self.lock_progress();
                self.state.notice = Some(Notice::Treasure { gold, lock });
                self.leave_room();
            }
            Campfire => {
                let hp = self.heal(f64::from(room.heal_percent) / 100.0);
                self.state.notice = Some(Notice::Campfire { hp });
                self.leave_room();
            }
            Shrine => {
                self.state.blessing_due = true;
                self.leave_room();
            }
            // Crossed without settling anything.
            Start | Well | Entrance | Wanderer | WarpA | WarpB | Empty => {
                self.clear_room();
                self.advance();
            }
        }
    }

    /// Who holds this room, as it was set.
    fn opponent_of(&self, room: &Room, rank: FoeRank) -> Opponent {
        let place = self.state.map.as_ref();
        Opponent {
            rank,
            name: room.foe.clone(),
            info: place.and_then(|place| place.rooms.get(&room.id)).cloned(),
            power: Power::of(room),
        }
    }

    fn meet_in(&mut self, room: &Room, level: i32) {
        let rank = match room.kind {
            RoomKind::Monster => FoeRank::Combat,
            RoomKind::Boss => FoeRank::Boss,
            _ => FoeRank::Elite,
        };
        let is_mimic = room.kind == RoomKind::Mimic;
        let mut opponent = self.opponent_of(room, rank);
        if is_mimic {
            opponent.name = None;
        }
        // Neither a seal nor a chest has a strength of its own.
        if is_mimic || room.kind == RoomKind::Seal {
            opponent.power = Power::PLAIN;
        }
        let foe = self.meet(level, opponent);
        if is_mimic {
            foe.name = MIMIC.to_string();
            foe.emoji = String::new();
            foe.is_mimic = true;
        }
        if room.kind == RoomKind::Prisoner {
            foe.captive = Some(room.captive);
        }
    }

    /// The corridor wasn't empty: the monster strikes first.
    fn fall_in_ambush(&mut self, room: &Room, level: i32) {
        let damage = self.wound(AMBUSH);
        let is_moonless = self.mood() == Mood::Moonless;
        let mut opponent = self.opponent_of(room, FoeRank::Combat);
        opponent.name = None;
        let foe = self.meet(level, opponent);
        // Coming back would play the first blow again and again.
        foe.is_ambush = true;
        if is_moonless {
            foe.bounty = Some(foe.bounty.unwrap_or(1.0) * MOONLESS_BOUNTY);
        }
        self.state.notice = Some(Notice::Ambush { damage });
    }

    fn start_trial(&mut self, room: &Room, level: i32) {
        let power = Power::of(room);
        self.state.trial = Some(TrialProgress {
            wave: 1,
            waves: room.waves,
            power: power.factor,
            power_reward: power.is_rewarded,
            is_rewarded: room.trial_reward,
        });
        self.meet(
            level,
            Opponent {
                power,
                ..Opponent::plain(FoeRank::Combat)
            },
        );
    }

    /// The stairs still stand, or a guardian holds what is left of them.
    fn try_falling_stairs(&mut self, room: &Room, level: i32) {
        let steps = self.state.map.as_ref().map_or(0, |place| place.steps);
        if steps <= room.collapse_steps {
            self.go_up(room.kind, false);
            return;
        }
        let opponent = self.opponent_of(room, FoeRank::Boss);
        self.meet(level, opponent);
        self.state.notice = Some(Notice::Collapsed);
    }

    fn known_event(&self, room_id: &str) -> Option<EventId> {
        let place = self.state.map.as_ref()?;
        place.rooms.get(room_id)?.event
    }

    /// Chooses where to come in.
    pub fn enter_by(&mut self, choice: usize) -> Result<(), Refusal> {
        let place = self.state.map.as_mut().ok_or(Refusal::WrongPhase)?;
        let chosen = place.entry_choices.get(choice);
        let chosen = chosen.ok_or(Refusal::BadChoice)?.clone();
        place.cleared = vec![chosen.clone()];
        place.pos = chosen;
        place.entry_choices = Vec::new();
        self.advance();
        Ok(())
    }
}

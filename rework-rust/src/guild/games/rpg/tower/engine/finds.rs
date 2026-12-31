//! What the rooms hold besides a fight: chests, traps, merchants and mentors.
use super::{
    notices::Notice,
    play::Play,
    state::{CurrentEvent, Phase},
};
use crate::{
    chance::js_numbers::{rounded, within},
    tower::{
        choices::{ChestKind, EventId, FoeRank, Heat, Mood, OfferKind},
        numbers::{
            foes::foe_stats,
            gear::{LootSource, drawn_gear},
            prices::chest_gold,
        },
    },
};

const TRAP: f64 = 0.12;
/// A trap is a bit quicker than the monsters of the floor.
const TRAP_SPEED: f64 = 1.2;

/// The chance that a mixed chest really holds a piece.
const CHEST_GEAR: f64 = 0.2;
const MIST_GOLD: f64 = 1.25;
/// How much dearer the merchants are for who chose it.
pub const GREED: f64 = 1.5;
/// The skills a mentor offers.
const MENTOR_OFFERS: usize = 3;

impl Play<'_> {
    /// Being quick avoids it: half of the times when as quick as the trap.
    pub fn spring_trap(&mut self, level: i32) {
        let growth = self.rules.floor_growth_percent;
        let speed = foe_stats(level, growth, FoeRank::Combat).speed * TRAP_SPEED;
        let own = self.fighting_stats().core.speed;
        let is_dodged = self.luck.happens(within(own / (speed * 2.0), 0.1, 0.75));
        let damage = if is_dodged { 0.0 } else { self.wound(TRAP) };
        self.state.notice = Some(Notice::Trap { damage, is_dodged });
    }

    pub fn open_chest(&mut self, kind: ChestKind, level: i32) -> f64 {
        let fortune = self.fortune();
        let mist = if self.mood() == Mood::Mist {
            MIST_GOLD
        } else {
            1.0
        };
        let gold = if kind == ChestKind::Gear {
            0.0
        } else {
            rounded(chest_gold(level, &mut self.luck) * fortune * mist)
        };
        self.state.gold += gold;
        let has_gear = match kind {
            ChestKind::Gear => true,
            ChestKind::Gold => false,
            ChestKind::Both => self.luck.happens(CHEST_GEAR * fortune),
        };
        if has_gear {
            self.find_treasure(level);
        }
        gold
    }

    pub fn find_treasure(&mut self, level: i32) {
        let gear = drawn_gear(level, LootSource::Treasure, &mut self.luck);
        self.state.pending_loot = Some(gear);
    }

    pub fn open_stall(&mut self, level: i32, kinds: &[OfferKind], price_percent: f64) {
        let greed = if self.has_heat(Heat::Greed) {
            GREED
        } else {
            1.0
        };
        let merchant = &self.rules.merchant;
        let percent = price_percent * greed;
        self.state.merchant = merchant.stall(level, kinds, percent, &mut self.luck);
        self.state.merchant_rerolled = false;
        self.state.phase = Phase::Merchant;
    }

    pub fn find_mentor(&mut self) {
        // Everything was bought at the start, or taught since.
        if self.state.skill_pool.is_empty() {
            self.state.notice = Some(Notice::MentorEmpty);
            self.leave_room();
            return;
        }
        let known = self.state.skill_pool.iter();
        let mut known: Vec<String> = known.map(|skill| skill.id.clone()).collect();
        self.state.mentor = Vec::new();
        while self.state.mentor.len() < MENTOR_OFFERS && !known.is_empty() {
            let taught = known.remove(self.luck.below(known.len()));
            self.state.mentor.push(taught);
        }
        self.state.phase = Phase::Mentor;
    }

    pub fn start_event(&mut self, known: Option<EventId>) {
        let id = known.unwrap_or_else(|| self.luck.one_of(EventId::ALL));
        self.state.event = Some(CurrentEvent { id });
        self.state.phase = Phase::Event;
    }
}

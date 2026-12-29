//! What winning a fight brings.
use super::{
    encounter::Encounter,
    notices::{CaptiveGift, GiftKind, Notice, Victory},
    opponents::{Opponent, Power},
    play::Play,
    start::MOST_POTIONS,
    state::Ghost,
};
use crate::{
    chance::js_numbers::rounded,
    tower::{
        choices::{CaptiveKind, FoeRank, Perk},
        numbers::{
            gear::{LootSource, drawn_gear, rescaled},
            prices::{chest_gold, fight_gold},
            shards::MOST_FORTUNE,
        },
    },
};

const GUARDIAN_HEAL: f64 = 0.3;
/// The gold of a freed prisoner, against a chest.
const CAPTIVE_GOLD: f64 = 2.0;

impl Play<'_> {
    /// What the luck bought with shards multiplies the gold and the loot by.
    pub fn fortune(&self) -> f64 {
        1.0 + self.state.fortune.clamp(0.0, MOST_FORTUNE)
    }

    pub fn win(&mut self, foe: Encounter) {
        let stats = self.stats();
        let level = self.level();
        let bounty = foe.bounty.unwrap_or(1.0);
        let fortune = self.fortune();
        let gold = fight_gold(level, foe.rank, stats.more_gold, &mut self.luck);
        let gold = rounded(gold * bounty * fortune);
        self.state.gold += gold;
        self.state.kills += 1;
        let is_guardian = foe.rank == FoeRank::Boss;
        if is_guardian {
            self.state.boss_kills += 1;
        }
        if self.next_wave(level, gold) {
            return;
        }

        // A mimic pays for its bite: its loot is certain.
        let trial = self.state.trial.take();
        let pays_like_guardian = trial.is_some_and(|trial| trial.is_rewarded);
        let chance = if pays_like_guardian {
            FoeRank::Boss.loot_chance()
        } else {
            foe.rank.loot_chance()
        };
        let chance = (chance * bounty * fortune).min(1.0);
        if foe.is_mimic || self.luck.happens(chance) {
            let source = LootSource::Foe(foe.rank);
            self.state.pending_loot = Some(drawn_gear(level, source, &mut self.luck));
        }
        if let (Some(lair), Some(place)) = (&foe.wanderer, &mut self.state.map) {
            place.wanderers.retain(|wanderer| wanderer.lair != *lair);
        }
        let captive = foe.captive.map(|kind| self.free(kind, level));
        // The gear of who fell here comes before the loot of the monster.
        let ghost = self.take_ghost();
        if let Some(ghost) = &ghost {
            self.state.pending_loot = Some(rescaled(&ghost.gear, level));
        }

        let mut healed = self.heal(stats.heal_after_fight);
        if pays_like_guardian {
            healed += self.heal(GUARDIAN_HEAL);
        }
        if is_guardian {
            healed += self.heal(GUARDIAN_HEAL);
            if self.has_perk(Perk::GuardianPotion) {
                self.state.potions = Ord::min(MOST_POTIONS, self.state.potions + 1);
            }
        }

        // On the oldest floors a trial was still an exit.
        let place = self.state.map.as_ref();
        let has_no_exit = place.is_some_and(|place| place.layout.exit().is_none());
        let closes_floor = is_guardian_floor(self, is_guardian)
            || (place.is_some() && (foe.opens_exit || (trial.is_some() && has_no_exit)));
        let mut victory = Victory {
            name: foe.name,
            emoji: foe.emoji,
            gold,
            healed,
            climbed: None,
            lock: None,
            ghost: ghost.map(|ghost| ghost.user_id),
            captive,
        };
        if closes_floor && self.state.map.is_some() {
            victory.climbed = self.leave_floor(is_guardian);
        } else {
            self.progress(closes_floor, false);
            self.clear_room();
            if closes_floor {
                self.state.safe_leave = true;
            }
            victory.lock = self.lock_progress();
        }
        self.state.notice = Some(Notice::Victory(victory));
        self.advance();
    }

    /// While a trial has waves left the next one comes at once, without any
    /// loot nor rest.
    fn next_wave(&mut self, level: i32, gold: f64) -> bool {
        let Some(trial) = self.state.trial.as_mut() else {
            return false;
        };
        if trial.wave >= trial.waves {
            return false;
        }
        trial.wave += 1;
        let (wave, waves) = (trial.wave, trial.waves);
        let power = Power {
            factor: trial.power,
            is_rewarded: trial.power_reward,
        };
        self.state.notice = Some(Notice::Wave { wave, waves, gold });
        let rank = if wave == waves {
            FoeRank::Elite
        } else {
            FoeRank::Combat
        };
        self.meet(
            level,
            Opponent {
                power,
                ..Opponent::plain(rank)
            },
        );
        true
    }

    /// The freed prisoner gives what was asked of them, or gold when it makes
    /// no sense any more.
    fn free(&mut self, kind: CaptiveKind, level: i32) -> CaptiveGift {
        let wanted = match kind {
            CaptiveKind::Random => {
                let gifts = [GiftKind::Gold, GiftKind::Potion, GiftKind::Ally];
                self.luck.one_of(gifts)
            }
            CaptiveKind::Gold => GiftKind::Gold,
            CaptiveKind::Potion => GiftKind::Potion,
            CaptiveKind::Ally => GiftKind::Ally,
        };
        if wanted == GiftKind::Ally && !self.state.has_ally {
            self.state.has_ally = true;
            return CaptiveGift {
                kind: GiftKind::Ally,
                amount: 0.0,
            };
        }
        if wanted == GiftKind::Potion && self.state.potions < MOST_POTIONS {
            self.state.potions += 1;
            return CaptiveGift {
                kind: GiftKind::Potion,
                amount: 1.0,
            };
        }
        let gold = chest_gold(level, &mut self.luck) * CAPTIVE_GOLD;
        self.state.gold += gold;
        CaptiveGift {
            kind: GiftKind::Gold,
            amount: gold,
        }
    }

    /// The ghost of this room, with the climb it comes from for the caller to
    /// mark.
    fn take_ghost(&mut self) -> Option<Ghost> {
        let place = self.state.map.as_mut()?;
        let mut ghosts = place.ghosts.iter();
        let found = ghosts.position(|ghost| ghost.room_id == place.pos)?;
        let ghost = place.ghosts.remove(found);
        self.state.ghost_taken = Some(ghost.run_id.clone());
        Some(ghost)
    }
}

/// Whether beating a guardian closes the floor: always on a map, only on the
/// floors of a guardian without any.
fn is_guardian_floor(play: &Play<'_>, is_guardian: bool) -> bool {
    if play.state.map.is_some() {
        return is_guardian;
    }
    play.floor.checked_rem(play.rules.boss_every) == Some(0)
}

//! The stories met on the way. The second choice never risks anything; the
//! first one is the bet.
use super::{
    Refusal,
    notices::{EventEnd, Notice},
    play::Play,
    start::MOST_POTIONS,
};
use crate::{
    chance::js_numbers::rounded,
    tower::{
        choices::EventId,
        numbers::{
            gear::Slot,
            prices::{blacksmith, chest_gold},
        },
    },
};

/// The health a blood altar takes.
const ALTAR: f64 = 0.2;
const SPRING_HEAL: f64 = 0.3;
const FORGED: f64 = 1.15;
/// The gold of a cursed pact, against a chest.
const PACT_GOLD: f64 = 3.0;

/// What an event gave or took: health, gold or a price.
struct Outcome {
    amount: f64,
    won: Option<bool>,
    item: Option<String>,
}

impl Outcome {
    const fn of(amount: f64) -> Self {
        Self {
            amount,
            won: None,
            item: None,
        }
    }
}

impl Play<'_> {
    pub fn settle_event(&mut self, option: usize) -> Result<(), Refusal> {
        let level = self.level();
        let id = self.state.event.ok_or(Refusal::WrongPhase)?.id;
        let outcome = match option {
            0 => self.bet_on(id, level)?,
            1 => self.stay_safe(id)?,
            _ => return Err(Refusal::BadChoice),
        };
        self.state.notice = Some(Notice::Event(EventEnd {
            id,
            option,
            amount: outcome.amount,
            won: outcome.won,
            item: outcome.item,
        }));
        self.state.event = None;
        self.leave_room();
        Ok(())
    }

    /// Goes away, or fills a flask at the spring.
    fn stay_safe(&mut self, id: EventId) -> Result<Outcome, Refusal> {
        if id != EventId::Spring {
            return Ok(Outcome::of(0.0));
        }
        if self.state.potions >= MOST_POTIONS {
            return Err(Refusal::PotionsFull);
        }
        self.state.potions += 1;
        Ok(Outcome::of(1.0))
    }

    fn bet_on(&mut self, id: EventId, level: i32) -> Result<Outcome, Refusal> {
        match id {
            EventId::BloodAltar => {
                let cost = (self.full_health() * ALTAR).floor();
                self.state.hp = (self.state.hp - cost).max(1.0);
                self.state.blessing_due = true;
                Ok(Outcome::of(cost))
            }
            EventId::Gambler => {
                let stake = (self.state.gold / 2.0).floor();
                if stake <= 0.0 {
                    return Err(Refusal::NoGold);
                }
                let won = self.luck.happens(0.5);
                self.state.gold += if won { stake } else { -stake };
                Ok(Outcome {
                    won: Some(won),
                    ..Outcome::of(stake)
                })
            }
            EventId::Spring => Ok(Outcome::of(self.heal(SPRING_HEAL))),
            EventId::Blacksmith => self.forge(level),
            EventId::CursedPact => {
                let gold = chest_gold(level, &mut self.luck) * PACT_GOLD;
                self.state.gold += gold;
                self.state.curse += 1;
                Ok(Outcome::of(gold))
            }
        }
    }

    /// Makes the weapon or the armor stronger.
    fn forge(&mut self, level: i32) -> Result<Outcome, Refusal> {
        let price = blacksmith(level);
        if self.state.gold < price {
            return Err(Refusal::NoGold);
        }
        let gear = &self.state.gear;
        let worn = [
            gear.weapon.as_ref().map(|_| Slot::Weapon),
            gear.armor.as_ref().map(|_| Slot::Armor),
        ];
        let worn: Vec<Slot> = worn.into_iter().flatten().collect();
        if worn.is_empty() {
            return Err(Refusal::NoGear);
        }
        let slot = *self.luck.pick(&worn).ok_or(Refusal::NoGear)?;
        let forged = |number: f64| {
            if number > 0.0 {
                rounded(number * FORGED).max(number + 1.0)
            } else {
                0.0
            }
        };
        let mut item = None;
        self.change_health(|state| {
            if let Some(piece) = state.gear.piece_mut(slot) {
                piece.attack = forged(piece.attack);
                piece.defense = forged(piece.defense);
                piece.speed = forged(piece.speed);
                piece.max_health = forged(piece.max_health);
                item = Some(piece.name.clone());
            }
        });
        self.state.gold -= price;
        Ok(Outcome {
            item,
            ..Outcome::of(price)
        })
    }
}

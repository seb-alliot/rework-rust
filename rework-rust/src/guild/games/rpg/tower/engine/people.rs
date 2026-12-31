//! Those met in the rooms who sell, teach or help, and what the player does of
//! a piece or a blessing.
use super::{
    Action, Refusal, notices::Notice, opponents::Opponent, play::Play, start::MOST_POTIONS,
};
use crate::tower::{
    choices::{FoeRank, OfferKind},
    engine::opponents::Power,
    numbers::{
        blessings::blessing,
        gear::{LootSource, drawn_gear},
        prices,
    },
};

/// The share of the health a drink at the fountain gives back.
pub const FOUNTAIN_HEAL: f64 = 0.4;

impl Play<'_> {
    pub fn meet_mercenary(&mut self, action: &Action) -> Result<(), Refusal> {
        match action {
            Action::Hire => {
                // A second one would be of no use.
                if self.state.has_ally {
                    return Err(Refusal::BadChoice);
                }
                let gold = prices::mercenary(self.level());
                self.pay(gold)?;
                self.state.has_ally = true;
                self.state.notice = Some(Notice::Hired { gold });
            }
            Action::Leave => {}
            _ => return Err(Refusal::WrongPhase),
        }
        self.leave_room();
        Ok(())
    }

    pub fn meet_mentor(&mut self, action: &Action) -> Result<(), Refusal> {
        match action {
            Action::Learn(choice) => {
                let id = self.state.mentor.get(*choice).ok_or(Refusal::BadChoice)?;
                let mut pool = self.state.skill_pool.iter();
                let place = pool.position(|skill| skill.id == *id);
                let place = place.ok_or(Refusal::BadChoice)?;
                let gold = prices::mentor(self.level());
                self.pay(gold)?;
                let skill = self.state.skill_pool.remove(place);
                self.state.notice = Some(Notice::Learned {
                    name: skill.name.clone(),
                    emoji: skill.emoji.clone(),
                    gold,
                });
                self.state.skills.push(skill);
            }
            Action::Leave => {}
            _ => return Err(Refusal::WrongPhase),
        }
        self.state.mentor = Vec::new();
        self.leave_room();
        Ok(())
    }

    pub fn meet_toll(&mut self, action: &Action) -> Result<(), Refusal> {
        let place = self.state.map.as_ref().ok_or(Refusal::WrongPhase)?;
        let room = place.layout.room(&place.pos);
        match action {
            Action::Pay => {
                let gold = room.map_or(60.0, |room| f64::from(room.toll_gold));
                self.pay(gold)?;
                let climbed = self.leave_floor(false);
                self.state.notice = Some(Notice::TollPaid { gold, climbed });
                self.advance();
            }
            Action::Force => {
                let opponent = Opponent {
                    info: place.rooms.get(&place.pos).cloned(),
                    power: room.map_or(Power::PLAIN, Power::of),
                    ..Opponent::plain(FoeRank::Elite)
                };
                let level = self.level();
                self.meet(level, opponent).opens_exit = true;
            }
            // The toll stays there, for later.
            Action::Leave => {
                self.step_back();
                self.advance();
            }
            _ => return Err(Refusal::WrongPhase),
        }
        Ok(())
    }

    pub fn meet_oracle(&mut self, action: &Action) -> Result<(), Refusal> {
        match action {
            Action::Reveal => {
                let gold = prices::oracle(self.level());
                self.pay(gold)?;
                let place = self.state.map.as_mut().ok_or(Refusal::WrongPhase)?;
                // Without any fog there is only the way out to show.
                let is_revealed = place.layout.is_hidden();
                if is_revealed {
                    place.is_revealed = true;
                } else {
                    let exit = place.layout.exit();
                    place.oracle_path =
                        exit.and_then(|exit| place.layout.path(&place.pos, &exit.id));
                }
                self.state.notice = Some(Notice::Oracle { gold, is_revealed });
            }
            Action::Leave => {}
            _ => return Err(Refusal::WrongPhase),
        }
        self.leave_room();
        Ok(())
    }

    /// The fountain is shared by the whole server: the caller writes what this
    /// action gave or took.
    pub fn meet_fountain(&mut self, action: &Action) -> Result<(), Refusal> {
        match action {
            Action::Drink => {
                let cost = prices::fountain_drink(self.level());
                if self.state.fountain_pool < cost {
                    return Err(Refusal::FountainDry);
                }
                if self.state.hp >= self.full_health() {
                    return Err(Refusal::HpFull);
                }
                self.state.fountain_delta = -cost;
                let hp = self.heal(FOUNTAIN_HEAL);
                self.state.notice = Some(Notice::FountainDrink { hp, cost });
            }
            Action::Donate => {
                let gold = prices::fountain_gift(self.level());
                self.pay(gold)?;
                self.state.fountain_delta = gold;
                self.state.notice = Some(Notice::FountainDonate { gold });
            }
            Action::Leave => {}
            _ => return Err(Refusal::WrongPhase),
        }
        self.leave_room();
        Ok(())
    }

    pub fn meet_merchant(&mut self, action: &Action) -> Result<(), Refusal> {
        match action {
            Action::Leave => {
                self.state.merchant = Vec::new();
                self.state.merchant_rerolled = false;
                self.leave_room();
                Ok(())
            }
            Action::Reroll => self.renew_stall(),
            Action::Buy(choice) => self.buy(*choice),
            _ => Err(Refusal::WrongPhase),
        }
    }

    /// New gear on the stall, once.
    fn renew_stall(&mut self) -> Result<(), Refusal> {
        let is_left = |kind: OfferKind, is_sold: bool| kind == OfferKind::Gear && !is_sold;
        let mut stall = self.state.merchant.iter();
        let has_gear = stall.any(|offer| is_left(offer.kind, offer.is_sold));
        if self.state.merchant_rerolled || !has_gear {
            return Err(Refusal::NoReroll);
        }
        let level = self.level();
        self.pay(self.rules.merchant.renewal_price(level))?;
        for offer in &mut self.state.merchant {
            if is_left(offer.kind, offer.is_sold) {
                offer.gear = Some(drawn_gear(level, LootSource::Merchant, &mut self.luck));
            }
        }
        self.state.merchant_rerolled = true;
        self.state.notice = Some(Notice::Rerolled);
        Ok(())
    }

    fn buy(&mut self, choice: usize) -> Result<(), Refusal> {
        let offer = self.state.merchant.get(choice).ok_or(Refusal::BadChoice)?;
        if offer.is_sold {
            return Err(Refusal::SoldOut);
        }
        let kind = offer.kind;
        let gear = offer.gear.clone();
        self.pay(offer.price)?;
        match kind {
            OfferKind::Potion => {
                if self.state.potions >= MOST_POTIONS {
                    return Err(Refusal::PotionsFull);
                }
                self.state.potions += 1;
            }
            OfferKind::Heal => {
                if self.state.hp >= self.full_health() {
                    return Err(Refusal::HpFull);
                }
                self.heal(f64::from(self.rules.merchant.heal_percent) / 100.0);
            }
            OfferKind::Gear => self.state.pending_loot = gear,
        }
        if let Some(offer) = self.state.merchant.get_mut(choice) {
            offer.is_sold = true;
        }
        self.state.notice = Some(Notice::Bought { kind });
        self.advance();
        Ok(())
    }

    /// Wears the piece found, or leaves it for some gold.
    pub fn settle_loot(&mut self, action: &Action) -> Result<(), Refusal> {
        let wears = match action {
            Action::Equip => true,
            Action::Discard => false,
            _ => return Err(Refusal::WrongPhase),
        };
        let loot = self.state.pending_loot.take().ok_or(Refusal::WrongPhase)?;
        if wears {
            self.state.notice = Some(Notice::Equipped {
                name: loot.name.clone(),
                emoji: loot.emoji.clone(),
            });
            let slot = loot.slot;
            self.change_health(|state| *state.gear.piece_mut(slot) = Some(loot));
        } else {
            let gold = prices::scrap(self.level());
            self.state.gold += gold;
            self.state.notice = Some(Notice::Scrapped { gold });
        }
        self.advance();
        Ok(())
    }

    pub fn receive_blessing(&mut self, choice: usize) -> Result<(), Refusal> {
        let id = self.state.blessing_choices.get(choice);
        let blessing = id.and_then(|id| blessing(id)).ok_or(Refusal::BadChoice)?;
        let before = self.state.blessings.get(blessing.id).copied();
        let rank = Ord::min(blessing.max_rank, before.unwrap_or(0) + 1);
        self.change_health(|state| {
            state.blessings.insert(blessing.id.to_string(), rank);
        });
        self.state.notice = Some(Notice::Blessed {
            id: blessing.id.to_string(),
            rank,
        });
        self.state.blessing_due = false;
        self.state.blessing_choices = Vec::new();
        self.advance();
        Ok(())
    }
}

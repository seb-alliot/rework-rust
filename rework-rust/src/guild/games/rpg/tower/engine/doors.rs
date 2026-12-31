//! The climbs without any map: each door is a floor.
use super::{Refusal, notices::Notice, opponents::Opponent, play::Play, state::Door};
use crate::tower::{choices::FoeRank, numbers::prices::chest_gold};

const CAMPFIRE_HEAL: f64 = 0.35;

impl Play<'_> {
    /// A door of a climb without any map: each one is a floor.
    pub fn open_door(&mut self, choice: usize) -> Result<(), Refusal> {
        let door = *self.state.doors.get(choice).ok_or(Refusal::BadChoice)?;
        let info = self.state.door_info.get(choice).cloned();
        self.state.doors = Vec::new();
        self.state.door_info = Vec::new();
        let floor = self.floor;
        let rank = match door {
            Door::Combat => FoeRank::Combat,
            Door::Elite => FoeRank::Elite,
            Door::Boss => FoeRank::Boss,
            Door::Treasure => {
                let gold = chest_gold(floor, &mut self.luck);
                self.state.gold += gold;
                self.find_treasure(floor);
                self.state.notice = Some(Notice::Treasure { gold, lock: None });
                self.leave_room();
                return Ok(());
            }
            Door::Campfire => {
                let hp = self.heal(CAMPFIRE_HEAL);
                self.state.notice = Some(Notice::Campfire { hp });
                self.leave_room();
                return Ok(());
            }
            Door::Event => {
                self.start_event(info.and_then(|info| info.event));
                return Ok(());
            }
            Door::Merchant => {
                let offers = self.rules.merchant.offers.clone();
                self.open_stall(floor, &offers, 100.0);
                return Ok(());
            }
        };
        self.meet(
            floor,
            Opponent {
                info,
                ..Opponent::plain(rank)
            },
        );
        Ok(())
    }
}

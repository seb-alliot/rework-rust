//! The matches of each kind of phase.
use super::{EMPTY, PENDING, Slot, rounds::picked_by_hand};
use crate::answer::{Entrant, LayoutState, Match, MatchKind, MatchStatus, Phase, PhaseKind, Stage};

/// Numbers the matches, one after the other through the whole tournament.
pub(super) struct Drawer {
    pub(super) number: i64,
}

/// The stage a match is in.
pub(super) struct Place<'a> {
    pub(super) phase: usize,
    pub(super) stage: &'a str,
    pub(super) round: usize,
    pub(super) position: usize,
    pub(super) best_of: i64,
}

impl Drawer {
    fn open(&mut self, place: &Place, kind: MatchKind, slots: Vec<Option<Entrant>>) -> Match {
        self.number += 1;
        Match {
            phase: place.phase,
            stage: place.stage.to_owned(),
            round: place.round as i64,
            position: place.position as i64,
            number: self.number,
            kind,
            best_of: place.best_of,
            slots,
            scores: None,
            winner: None,
            status: MatchStatus::Waiting,
            forfeit: false,
            schedule: None,
        }
    }

    /// The match, who goes on, and who is out.
    pub(super) fn duel(&mut self, place: &Place, a: Slot, b: Slot) -> (Match, Slot, Slot) {
        let is_known = a.is_known && b.is_known;
        if !is_known || (a.entrant.is_some() && b.entrant.is_some()) {
            let mut played = self.open(place, MatchKind::Duel, vec![a.entrant, b.entrant]);
            if is_known {
                played.status = MatchStatus::Ready;
            }
            return (played, PENDING, PENDING);
        }
        let slots = vec![a.entrant.clone(), b.entrant.clone()];
        let mut played = self.open(place, MatchKind::Duel, slots);
        played.status = MatchStatus::Bye;
        played.winner = [&a, &b].iter().position(|slot| slot.entrant.is_some());
        let winner = if a.entrant.is_some() { a } else { b };
        (played, winner, EMPTY)
    }

    pub(super) fn lobby(&mut self, place: &Place, members: &[Entrant]) -> Match {
        let slots = members.iter().cloned().map(Some).collect();
        let mut played = self.open(place, MatchKind::Heat, slots);
        if members.iter().all(|member| !member.placeholder) {
            played.status = MatchStatus::Ready;
        }
        played
    }

    pub(super) fn stages(
        &mut self,
        index: usize,
        phase: &Phase,
        players: &[Entrant],
    ) -> (Vec<Stage>, LayoutState) {
        let smallest = if phase.kind == PhaseKind::Groups {
            2
        } else {
            1
        };
        let (picked, layout) = picked_by_hand(phase, players, smallest);
        let stages = match phase.kind {
            PhaseKind::Single => self.single(index, phase, players, picked),
            PhaseKind::Double => self.double(index, phase, players, picked),
            PhaseKind::Groups => self.groups(index, phase, players, picked),
            PhaseKind::Swiss => self.swiss(index, phase, players, picked),
            PhaseKind::Points => self.points(index, phase, players, picked),
            PhaseKind::Heats => self.heats(index, phase, players, picked),
        };
        (stages, layout)
    }
}

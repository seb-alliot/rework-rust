//! The signs of the rooms where someone waits.
use super::Sign;
use crate::tower_look::palettes::STONE;

impl Sign<'_> {
    pub(super) fn crossed_swords(&mut self) {
        for side in [1.0, -1.0] {
            let blade = self.shape().jump(-0.7 * side, -0.7).line(0.7 * side, 0.7);
            self.draw(&blade);
            let guard = self
                .shape()
                .jump(0.35 * side - 0.25, 0.35 + 0.25 * side)
                .line(0.35 * side + 0.25, 0.35 - 0.25 * side);
            self.draw(&guard);
        }
    }

    pub(super) fn skull(&mut self) {
        let skull = self.shape().disc(0.0, -0.15, 0.6);
        let jaw = self.shape().rectangle((-0.35, 0.3), (0.7, 0.45));
        self.fill(&skull);
        self.fill(&jaw);
        for x in [-0.25, 0.25] {
            let eye = self.shape().disc(x, -0.15, 0.15);
            self.canvas.fill(&eye, STONE.floor);
        }
    }

    pub(super) fn crown(&mut self) {
        let crown = self.polygon(&[
            (-0.8, 0.5),
            (-0.8, -0.5),
            (-0.4, 0.0),
            (0.0, -0.7),
            (0.4, 0.0),
            (0.8, -0.5),
            (0.8, 0.5),
        ]);
        self.fill(&crown);
    }

    /// One holds until the last wave.
    pub(super) fn hourglass(&mut self) {
        let glass = self.polygon(&[
            (-0.6, -0.8),
            (0.6, -0.8),
            (0.0, 0.0),
            (0.6, 0.8),
            (-0.6, 0.8),
            (0.0, 0.0),
        ]);
        self.fill(&glass);
    }

    pub(super) fn spikes(&mut self) {
        for x in [-0.6, 0.0, 0.6] {
            let spike = self.polygon(&[(x - 0.3, 0.6), (x, -0.6), (x + 0.3, 0.6)]);
            self.fill(&spike);
        }
    }

    pub(super) fn bars(&mut self) {
        for x in [-0.5, 0.0, 0.5] {
            let bar = self.shape().jump(x, -0.8).line(x, 0.8);
            self.draw(&bar);
        }
        let ends = self
            .shape()
            .jump(-0.8, -0.8)
            .line(0.8, -0.8)
            .jump(-0.8, 0.8)
            .line(0.8, 0.8);
        self.draw(&ends);
    }

    /// A head, shoulders, and a sword held up.
    pub(super) fn soldier(&mut self) {
        let head = self.shape().disc(-0.15, -0.35, 0.28);
        self.fill(&head);
        let shoulders = self
            .shape()
            .jump(-0.7, 0.8)
            .curve((-0.15, -0.1), 0.4, 0.8)
            .closed();
        self.fill(&shoulders);
        let sword = self.shape().jump(0.45, 0.3).line(0.8, -0.8);
        self.draw(&sword);
    }

    /// Two pages and where they are bound.
    pub(super) fn book(&mut self) {
        let pages = self
            .shape()
            .jump(0.0, -0.45)
            .curve((-0.4, -0.7), -0.85, -0.5)
            .line(-0.85, 0.6)
            .curve((-0.4, 0.4), 0.0, 0.65)
            .curve((0.4, 0.4), 0.85, 0.6)
            .line(0.85, -0.5)
            .curve((0.4, -0.7), 0.0, -0.45)
            .closed();
        self.fill(&pages);
        let binding = self.shape().jump(0.0, -0.45).line(0.0, 0.65);
        self.carve(&binding, 0.12);
    }

    pub(super) fn eye(&mut self) {
        let lids = self
            .shape()
            .jump(-0.85, 0.0)
            .curve((0.0, -0.75), 0.85, 0.0)
            .curve((0.0, 0.75), -0.85, 0.0)
            .closed();
        self.draw(&lids);
        let pupil = self.disc(0.28);
        self.fill(&pupil);
    }
}

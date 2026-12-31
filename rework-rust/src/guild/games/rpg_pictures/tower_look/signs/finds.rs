//! The signs of the rooms that give something.
use std::f64::consts::{FRAC_PI_2, FRAC_PI_4, PI};

use super::Sign;

impl Sign<'_> {
    pub(super) fn water_drop(&mut self) {
        let drop = self
            .shape()
            .jump(0.0, -0.85)
            .curve((0.75, 0.05), 0.55, 0.45)
            .arc((0.0, 0.3), 0.58, 0.25, PI - 0.25)
            .curve((-0.75, 0.05), 0.0, -0.85)
            .closed();
        self.fill(&drop);
    }

    pub(super) fn chest(&mut self) {
        let chest = self.shape().rectangle((-0.75, -0.45), (1.5, 1.05));
        self.draw(&chest);
        let lid = self.shape().jump(-0.75, -0.05).line(0.75, -0.05);
        self.draw(&lid);
        let lock = self.shape().rectangle((-0.12, -0.2), (0.24, 0.3));
        self.fill(&lock);
    }

    pub(super) fn campfire(&mut self) {
        let flame = self
            .shape()
            .jump(0.0, -0.85)
            .bend((0.75, -0.15), (0.6, 0.6), 0.0, 0.6)
            .bend((-0.6, 0.6), (-0.75, -0.15), 0.0, -0.85);
        self.fill(&flame);
        let logs = self
            .shape()
            .jump(-0.7, 0.85)
            .line(0.7, 0.6)
            .jump(0.7, 0.85)
            .line(-0.7, 0.6);
        self.draw(&logs);
    }

    pub(super) fn purse(&mut self) {
        let (ring, coin) = (self.disc(0.7), self.disc(0.3));
        self.draw(&ring);
        self.fill(&coin);
    }

    pub(super) fn star(&mut self) {
        // Four long points and, between them, four short ones.
        let points: [(f64, f64); 8] = std::array::from_fn(|place| {
            let angle = FRAC_PI_4 * place as f64 - FRAC_PI_2;
            let away = if place % 2 == 0 { 0.85 } else { 0.3 };
            (angle.cos() * away, angle.sin() * away)
        });
        let star = self.polygon(&points);
        self.fill(&star);
    }
}

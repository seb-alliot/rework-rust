//! The signs of the rooms one comes in or goes out by.
use std::f64::consts::PI;

use guild_rpg::chance::js_numbers::rounded;

use super::Sign;
use crate::drawing::Side;

/// Steps that go up to the right.
const STEPS: [(f64, f64); 8] = [
    (-0.8, 0.7),
    (-0.8, 0.2),
    (-0.25, 0.2),
    (-0.25, -0.25),
    (0.3, -0.25),
    (0.3, -0.7),
    (0.8, -0.7),
    (0.8, 0.7),
];

impl Sign<'_> {
    /// An arch, `half` wide on each side.
    fn arch(&mut self, half: f64) {
        let arch = self
            .shape()
            .jump(-half, 0.8)
            .line(-half, -0.1)
            .arc((0.0, -0.1), half, PI, 0.0)
            .line(half, 0.8);
        self.draw(&arch);
    }

    pub(super) fn doorway(&mut self) {
        self.arch(0.6);
    }

    /// A door, and an arrow that goes in.
    pub(super) fn entrance(&mut self) {
        self.arch(0.6);
        let arrow = self
            .shape()
            .jump(0.0, -0.4)
            .line(0.0, 0.4)
            .jump(-0.25, 0.15)
            .line(0.0, 0.4)
            .line(0.25, 0.15);
        self.draw(&arrow);
    }

    /// An arch closed by bars.
    pub(super) fn gate(&mut self) {
        self.arch(0.7);
        for x in [-0.3, 0.0, 0.3] {
            let bar = self.shape().jump(x, -0.5).line(x, 0.8);
            self.draw(&bar);
        }
    }

    /// A hole and its bottom.
    pub(super) fn well(&mut self) {
        let (rim, bottom) = (self.disc(0.75), self.disc(0.4));
        self.draw(&rim);
        self.fill(&bottom);
    }

    pub(super) fn steps(&mut self) {
        let steps = self.polygon(&STEPS);
        self.fill(&steps);
    }

    pub(super) fn broken_steps(&mut self) {
        self.steps();
        let crack = self
            .shape()
            .jump(0.1, -0.9)
            .line(-0.1, -0.2)
            .line(0.15, 0.2)
            .line(-0.05, 0.8);
        self.carve(&crack, 0.12);
    }

    pub(super) fn coin(&mut self) {
        let (coin, ring) = (self.disc(0.7), self.disc(0.4));
        self.fill(&coin);
        self.carve(&ring, 0.14);
    }

    /// One goes up without anything to open.
    pub(super) fn arrow_up(&mut self) {
        let arrow = self.polygon(&[
            (0.0, -0.8),
            (0.7, 0.0),
            (0.25, 0.0),
            (0.25, 0.75),
            (-0.25, 0.75),
            (-0.25, 0.0),
            (-0.7, 0.0),
        ]);
        self.fill(&arrow);
    }

    /// Two circles and a point, as a rune.
    pub(super) fn seal(&mut self) {
        let (outer, inner, point) = (self.disc(0.75), self.disc(0.4), self.disc(0.12));
        self.draw(&outer);
        self.draw(&inner);
        self.fill(&point);
    }

    /// A whirl and the letter of its end.
    pub(super) fn portal(&mut self, letter: &str) {
        let whirl = self.shape().oval((0.0, 0.0), (0.8, 0.55), 0.0);
        self.draw(&whirl);
        self.letter(letter, 0.6, 0.03);
    }

    /// Something happens here.
    pub(super) fn question(&mut self) {
        self.letter("?", 0.9, 0.04);
    }

    /// Writes one letter, its size and how low it is being parts of the whole sign.
    fn letter(&mut self, letter: &str, size: f64, lower: f64) {
        let whole = self.half * 2.0;
        let place = (self.x, self.y + whole * lower);
        let size = rounded(whole * size);
        self.canvas
            .write(letter, place, size, self.ink, Side::Center);
    }
}

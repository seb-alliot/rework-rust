//! The outlines of the shapes, drawn point after point as on the canvas of a browser.
use std::f64::consts::{FRAC_PI_2, PI, TAU};

use tiny_skia::{Path, PathBuilder};

/// An outline whose points are counted from an origin, at a scale: a sign keeps its shape
/// at any size.
#[derive(Clone)]
pub struct Outline {
    path: PathBuilder,
    x: f64,
    y: f64,
    scale: f64,
}

impl Outline {
    /// One counted from `x` and `y`, a point 1 away being drawn `scale` away.
    pub fn at(x: f64, y: f64, scale: f64) -> Self {
        Self {
            path: PathBuilder::new(),
            x,
            y,
            scale,
        }
    }

    /// One that starts at this point of the picture.
    pub fn from(x: f64, y: f64) -> Self {
        Self::at(0.0, 0.0, 1.0).jump(x, y)
    }

    pub fn circle(x: f64, y: f64, radius: f64) -> Self {
        Self::at(x, y, 1.0).disc(0.0, 0.0, radius)
    }

    /// A rectangle whose corners are quarters of a circle.
    pub fn rounded(x: f64, y: f64, width: f64, height: f64, radius: f64) -> Self {
        let (right, bottom) = (width - radius, height - radius);
        Self::at(x, y, 1.0)
            .jump(radius, 0.0)
            .arc((right, radius), radius, -FRAC_PI_2, 0.0)
            .arc((right, bottom), radius, 0.0, FRAC_PI_2)
            .arc((radius, bottom), radius, FRAC_PI_2, PI)
            .arc((radius, radius), radius, PI, PI + FRAC_PI_2)
            .closed()
    }

    /// A rectangle whose corners are curves pulled by their point, a little squarer than
    /// the quarters of a circle.
    pub fn softened(x: f64, y: f64, width: f64, height: f64, radius: f64) -> Self {
        let radius = radius.min(width / 2.0).min(height / 2.0);
        let (right, bottom) = (width - radius, height - radius);
        Self::at(x, y, 1.0)
            .jump(radius, 0.0)
            .line(right, 0.0)
            .curve((width, 0.0), width, radius)
            .line(width, bottom)
            .curve((width, height), right, height)
            .line(radius, height)
            .curve((0.0, height), 0.0, bottom)
            .line(0.0, radius)
            .curve((0.0, 0.0), radius, 0.0)
            .closed()
    }

    /// `None` when nothing was drawn.
    pub(super) fn path(&self) -> Option<Path> {
        self.path.clone().finish()
    }

    fn placed(&self, x: f64, y: f64) -> (f32, f32) {
        let x = self.x + x * self.scale;
        let y = self.y + y * self.scale;
        (x as f32, y as f32)
    }

    /// Goes on from another point, without a line to it.
    pub fn jump(mut self, x: f64, y: f64) -> Self {
        let (x, y) = self.placed(x, y);
        self.path.move_to(x, y);
        self
    }

    pub fn line(mut self, x: f64, y: f64) -> Self {
        let (x, y) = self.placed(x, y);
        self.path.line_to(x, y);
        self
    }

    /// A curve pulled by one point.
    pub fn curve(mut self, pull: (f64, f64), x: f64, y: f64) -> Self {
        let pull = self.placed(pull.0, pull.1);
        let (x, y) = self.placed(x, y);
        self.path.quad_to(pull.0, pull.1, x, y);
        self
    }

    /// A curve pulled by two points.
    pub fn bend(mut self, first: (f64, f64), second: (f64, f64), x: f64, y: f64) -> Self {
        let first = self.placed(first.0, first.1);
        let second = self.placed(second.0, second.1);
        let (x, y) = self.placed(x, y);
        self.path
            .cubic_to(first.0, first.1, second.0, second.1, x, y);
        self
    }

    /// Follows a circle clockwise between two angles, after a line to its first point.
    pub fn arc(self, center: (f64, f64), radius: f64, from: f64, to: f64) -> Self {
        self.turn(center, (radius, radius), 0.0, (from, to))
    }

    pub fn disc(self, x: f64, y: f64, radius: f64) -> Self {
        self.oval((x, y), (radius, radius), 0.0)
    }

    pub fn oval(self, center: (f64, f64), radii: (f64, f64), tilt: f64) -> Self {
        let (sin, cos) = tilt.sin_cos();
        let start = (center.0 + cos * radii.0, center.1 + sin * radii.0);
        let outline = self.jump(start.0, start.1);
        outline.turn(center, radii, tilt, (0.0, TAU)).closed()
    }

    pub fn rectangle(self, (x, y): (f64, f64), (width, height): (f64, f64)) -> Self {
        self.jump(x, y)
            .line(x + width, y)
            .line(x + width, y + height)
            .line(x, y + height)
            .closed()
    }

    pub fn closed(mut self) -> Self {
        self.path.close();
        self
    }

    fn turn(
        mut self,
        center: (f64, f64),
        radii: (f64, f64),
        tilt: f64,
        (from, to): (f64, f64),
    ) -> Self {
        let whole = to - from >= TAU;
        let turned = if whole {
            TAU
        } else {
            (to - from).rem_euclid(TAU)
        };
        let (sin, cos) = tilt.sin_cos();
        let tilted = |x: f64, y: f64| (x * cos - y * sin, x * sin + y * cos);
        // Where an angle is on the circle, and which way the circle goes there.
        let on_circle = |angle: f64| {
            let (up, along) = angle.sin_cos();
            let away = tilted(along * radii.0, up * radii.1);
            let way = tilted(-up * radii.0, along * radii.1);
            ((center.0 + away.0, center.1 + away.1), way)
        };

        let ((x, y), _) = on_circle(from);
        self = if self.path.is_empty() {
            self.jump(x, y)
        } else {
            self.line(x, y)
        };
        // One curve can't follow more than a quarter without leaving the circle.
        let quarters = (turned / FRAC_PI_2).ceil();
        let step = turned / quarters.max(1.0);
        let pull = 4.0 / 3.0 * (step / 4.0).tan();
        for quarter in 0..quarters as u32 {
            let start = from + f64::from(quarter) * step;
            let (left, leaving) = on_circle(start);
            let (reached, arriving) = on_circle(start + step);
            let first = (left.0 + leaving.0 * pull, left.1 + leaving.1 * pull);
            let second = (reached.0 - arriving.0 * pull, reached.1 - arriving.1 * pull);
            self = self.bend(first, second, reached.0, reached.1);
        }
        self
    }
}

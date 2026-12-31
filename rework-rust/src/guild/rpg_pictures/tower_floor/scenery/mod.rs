//! What surrounds the rooms of a floor: it says nothing the rooms don't say, and is drawn
//! from the layout, so that a floor stays the same from one click to the next.
mod air;
mod foreground;
mod props;
mod small_things;
mod walls;

use guild_rpg::{
    chance::SeededRng,
    tower::choices::{Mood, Theme},
};

use crate::tower_look::palettes::Palette;

/// The Tower as it stands on the picture, shared by all that is drawn around it.
pub struct Scene {
    pub width: f64,
    pub height: f64,
    /// The top left corner of the walls, and how far they go.
    pub x: f64,
    pub y: f64,
    pub walls_width: f64,
    pub walls_height: f64,
    /// How thick the walls around the rooms are.
    pub wall: f64,
    /// Where the merlons start, and how high they are.
    pub top: f64,
    pub merlon: f64,
    pub palette: &'static Palette,
    pub theme: Theme,
    pub mood: Mood,
    /// Comes from the layout.
    pub seed: i32,
}

impl Scene {
    /// The luck of one layer, which owes nothing to the others.
    const fn luck(&self, layer: i32) -> SeededRng {
        SeededRng::new(self.seed ^ layer)
    }

    fn right(&self) -> f64 {
        self.x + self.walls_width
    }

    fn bottom(&self) -> f64 {
        self.y + self.walls_height
    }

    /// The foot of the walk behind the merlons.
    fn under_the_walk(&self) -> f64 {
        self.top + self.merlon + 12.0
    }
}

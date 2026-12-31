//! A floor of the Tower, with its rooms and who is in them.
mod ladder;
mod plan;
mod scenery;

use std::collections::BTreeMap;

use guild_rpg::tower::{
    choices::{Mood, Theme},
    map::Floor,
};

use crate::{
    drawing::{Canvas, painted},
    tower_look::{
        masonry::{banner, battlements, bricks, plate, sky},
        palettes::palette_of,
    },
};
use ladder::WIDTH as LADDER_WIDTH;
use scenery::Scene;

/// How thick the walls around the rooms are.
const WALL: f64 = 22.0;
const MARGIN: f64 = 36.0;
/// How high the merlons are, and where they start.
const MERLON: f64 = 26.0;
const TOP: f64 = 70.0;

/// Where a floor stands against the one of the player.
#[derive(Clone, Copy, Debug, PartialEq, Eq)]
pub enum RungPlace {
    Below,
    Here,
    Above,
}

/// A floor on the ladder beside the map.
pub struct Rung {
    pub floor: i32,
    pub label: String,
    pub place: RungPlace,
    /// `AUTO` follows the height.
    pub theme: Theme,
    /// The record of the server is here.
    pub is_record: bool,
}

/// A floor seen from above, with who is in it. The rooms are named by their identifier.
pub struct FloorPicture {
    /// Written on the foot of the Tower.
    pub title: String,
    pub floor: i32,
    pub layout: Floor,
    /// The room of the player. Only shown once cleared: before the choice of an entrance,
    /// they are nowhere.
    pub place: String,
    pub cleared: Vec<String>,
    /// The rooms they may go to, not done yet.
    pub targets: Vec<String>,
    /// The floors around, from the highest.
    pub ladder: Vec<Rung>,
    /// Under the ladder, when the server has a record.
    pub record: Option<String>,
    /// The rooms seen through the fog, `None` when nothing is hidden.
    pub seen: Option<Vec<String>>,
    /// How many traits and mechanics the opponent of a room has.
    pub badges: BTreeMap<String, usize>,
    /// The rooms that still hold a key.
    pub keys: Vec<String>,
    /// Where the wandering monsters are.
    pub wanderers: Vec<String>,
    /// The way to the exit an oracle showed.
    pub path: Vec<String>,
    /// The rooms the clan of the player conquered.
    pub conquered: Vec<String>,
    /// The rooms on fire.
    pub fire: Vec<String>,
}

impl FloorPicture {
    /// The map as PNG, `None` when it can't be drawn.
    pub async fn draw(self) -> Option<Vec<u8>> {
        painted("étage de la Tour", move || self.canvas()).await
    }

    fn canvas(&self) -> Option<Canvas> {
        let longest = Ord::max(self.layout.width, self.layout.height);
        let tile = f64::from((460 / Ord::max(longest, 1)).clamp(30, 56));
        let walls_width = f64::from(self.layout.width) * tile + WALL * 2.0;
        let walls_height = f64::from(self.layout.height) * tile + WALL * 2.0;
        let theme = self.layout.theme_at(self.floor);
        let scene = Scene {
            width: MARGIN + walls_width + MARGIN + LADDER_WIDTH + 24.0,
            height: TOP + MERLON + 12.0 + walls_height + 70.0,
            x: MARGIN,
            y: TOP + MERLON + 12.0,
            walls_width,
            walls_height,
            wall: WALL,
            top: TOP,
            merlon: MERLON,
            palette: palette_of(theme),
            theme,
            mood: self.layout.mood,
            seed: self.seed(),
        };
        let mut canvas = Canvas::new(scene.width, scene.height)?;
        building(&mut canvas, &scene, &self.title);
        self.rooms(&mut canvas, &scene, tile);
        self.steps(
            &mut canvas,
            (MARGIN + walls_width + MARGIN, TOP),
            scene.height - TOP - 24.0,
        );
        Some(canvas)
    }

    /// Where the luck of the scenery starts: the print of the layout.
    fn seed(&self) -> i32 {
        u32::from_str_radix(&self.layout.print(), 36).map_or(0, u32::cast_signed)
    }
}

/// The night, the walls, and all that isn't a room.
fn building(canvas: &mut Canvas, scene: &Scene, title: &str) {
    let palette = scene.palette;
    let (x, y) = (scene.x, scene.y);
    let (width, height) = (scene.walls_width, scene.walls_height);
    let middle = x + width / 2.0;
    let has_moon = scene.mood != Mood::Moonless;
    let moon = has_moon.then_some((x + width - 34.0, 34.0));
    sky(canvas, (scene.width, scene.height), palette, moon);
    scene.air(canvas);
    banner(canvas, middle, TOP, palette.banner);
    let merlons = battlements(canvas, (x, TOP), (width, MERLON), palette);
    bricks(canvas, (x, y), (width, height), palette.stone, 14.0);
    let (foot, foot_size) = ((x - 14.0, y + height), (width + 28.0, 22.0));
    bricks(canvas, foot, foot_size, palette.dark_stone, 11.0);
    scene.walls(canvas);
    scene.foreground(canvas, &merlons);
    let plate_at = (middle, y + height + 44.0);
    plate(canvas, plate_at, title, palette.dark_stone);
}

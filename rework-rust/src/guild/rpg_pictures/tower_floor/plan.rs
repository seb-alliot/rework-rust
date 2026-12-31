//! The rooms of a floor, the ways between them, and who is there.
use guild_rpg::{
    chance::js_numbers::rounded,
    tower::{
        choices::RoomKind,
        map::{Room, Squares},
    },
};

use super::{FloorPicture, Scene, WALL};
use crate::{
    drawing::{Canvas, Outline, dashed_pen, pen},
    tower_look::{
        marks::{badge, check, fog, key, pawn, pennant, strength, wanderer},
        palettes::{GOLD, TEXT, color_of},
        rooms::{around, fire, held, looks_like, square, tinted, trace},
    },
};

/// Where the rooms are on the picture.
struct Grid {
    x: f64,
    y: f64,
    tile: f64,
}

impl Grid {
    /// A point of the grid, counted in squares.
    fn point(&self, x: f64, y: f64) -> (f64, f64) {
        (self.x + x * self.tile, self.y + y * self.tile)
    }

    fn middle(&self, (x, y): (i32, i32)) -> (f64, f64) {
        self.point(f64::from(x) + 0.5, f64::from(y) + 0.5)
    }
}

/// How many squares wide a room is.
const fn span(room: &Room) -> f64 {
    if matches!(room.kind, RoomKind::Boss) {
        2.0
    } else {
        1.0
    }
}

/// Whether the strength of the room may be shown. Those that hide an opponent say
/// nothing of it.
const fn tells_its_strength(kind: RoomKind) -> bool {
    use RoomKind::*;
    matches!(kind, Monster | Elite | Boss | Trial | Collapse | Prisoner)
}

fn holds(rooms: &[String], id: &str) -> bool {
    rooms.iter().any(|room| room == id)
}

impl FloorPicture {
    fn is_seen(&self, room: &Room) -> bool {
        self.seen.as_ref().is_none_or(|seen| holds(seen, &room.id))
    }

    pub(super) fn rooms(&self, canvas: &mut Canvas, scene: &Scene, tile: f64) {
        let grid = Grid {
            x: scene.x + WALL,
            y: scene.y + WALL,
            tile,
        };
        let squares = self.layout.squares();
        self.corridors(canvas, scene, &grid, &squares);
        self.portals(canvas, &grid);
        for room in self.layout.rooms.iter().filter(|room| self.is_seen(room)) {
            self.room(canvas, scene, &grid, room);
        }
        if self.seen.is_some() {
            self.fog(canvas, &grid, &squares);
        }
        for id in &self.wanderers {
            let room = self.layout.room(id).filter(|room| self.is_seen(room));
            if let Some(room) = room.filter(|room| room.id != self.place) {
                let middle = grid.middle((room.x, room.y));
                wanderer(canvas, middle, tile * 0.22);
            }
        }
        if holds(&self.cleared, &self.place)
            && let Some(room) = self.layout.room(&self.place)
        {
            let half = span(room) / 2.0;
            let middle = grid.point(f64::from(room.x) + half, f64::from(room.y) + half);
            pawn(canvas, middle, tile * 0.55);
        }
    }

    /// The ways between two rooms that touch. The rooms, drawn after, only leave what is
    /// between them.
    fn corridors(&self, canvas: &mut Canvas, scene: &Scene, grid: &Grid, squares: &Squares<'_>) {
        let ink = scene.palette.corridor;
        let width = grid.tile * 0.36;
        for room in self.layout.rooms.iter().filter(|room| self.is_seen(room)) {
            for (x, y) in room.squares() {
                let is_linked = |place: (i32, i32)| {
                    let other = squares.get(&place);
                    other.is_some_and(|other| self.is_seen(other))
                };
                let (left, top) = grid.middle((x, y));
                if is_linked((x + 1, y)) {
                    canvas.rectangle((left, top - width / 2.0), (grid.tile, width), ink);
                }
                if is_linked((x, y + 1)) {
                    canvas.rectangle((left - width / 2.0, top), (width, grid.tile), ink);
                }
            }
        }
    }

    /// The link of the portals, once both are known.
    fn portals(&self, canvas: &mut Canvas, grid: &Grid) {
        let end = |kind: RoomKind| {
            let mut rooms = self.layout.rooms.iter();
            let room = rooms.find(|room| room.kind == kind)?;
            self.is_seen(room).then(|| grid.middle((room.x, room.y)))
        };
        if let (Some(from), Some(to)) = (end(RoomKind::WarpA), end(RoomKind::WarpB)) {
            let link = Outline::from(from.0, from.1).line(to.0, to.1);
            let ink = color_of(RoomKind::WarpA).faded(0.55);
            canvas.stroke(&link, &dashed_pen(3.0, 6.0, 6.0), ink);
        }
    }

    fn room(&self, canvas: &mut Canvas, scene: &Scene, grid: &Grid, room: &Room) {
        let is_large = room.kind == RoomKind::Boss;
        let kind = looks_like(room.kind);
        let inset = rounded(grid.tile * 0.08).max(3.0);
        let corner = grid.point(f64::from(room.x), f64::from(room.y));
        let corner = (corner.0 + inset, corner.1 + inset);
        let size = span(room) * grid.tile - inset * 2.0;
        let is_done = holds(&self.cleared, &room.id) && !room.kind.is_entry();

        let radius = if is_large { 12.0 } else { 7.0 };
        let floor = square(corner, size, radius);
        canvas.fill(&floor, scene.palette.floor);
        let edge = if is_large { 3.0 } else { 2.0 };
        tinted(canvas, &floor, kind, edge, is_done);
        if holds(&self.path, &room.id) {
            let edge = around(corner, size, 1.0, radius + 1.0);
            canvas.stroke(&edge, &pen(3.0), GOLD);
        }
        if holds(&self.targets, &room.id) {
            let edge = around(corner, size, 2.0, radius + 2.0);
            canvas.stroke(&edge, &dashed_pen(2.0, 5.0, 4.0), TEXT);
        }

        if holds(&self.conquered, &room.id) {
            let top = (corner.0 + 3.0, corner.1 + 3.0);
            pennant(canvas, top, (grid.tile * 0.22).max(9.0));
        }
        if kind == RoomKind::Empty {
            scene.prop(canvas, &room.id, corner, size);
        }
        // It still burns once done: going through it again costs as much.
        if holds(&self.fire, &room.id) {
            fire(canvas, corner, size);
        }

        let middle = (corner.0 + size / 2.0, corner.1 + size / 2.0);
        if !is_done {
            held(canvas, kind, middle, size, 0.26);
            self.marks(canvas, grid.tile, room, corner, size);
            return;
        }
        let traced = size * if is_large { 0.42 } else { 0.55 };
        if trace(canvas, kind, middle, traced) {
            let place = (corner.0 + size * 0.8, corner.1 + size * 0.8);
            check(canvas, place, size * 0.26);
        } else {
            check(canvas, middle, size * 0.42);
        }
    }

    /// What a player should know before they go in.
    fn marks(&self, canvas: &mut Canvas, tile: f64, room: &Room, corner: (f64, f64), size: f64) {
        let (left, top) = corner;
        let (right, bottom) = (left + size, top + size);
        let traits = self.badges.get(&room.id).copied().unwrap_or_default();
        if traits > 0 {
            let place = (right - 2.0, top + 2.0);
            badge(canvas, place, (tile * 0.16).max(7.0), traits);
        }
        if holds(&self.keys, &room.id) {
            key(canvas, (left + 3.0, bottom - 3.0), (tile * 0.2).max(8.0));
        }
        if room.power_percent != 100 && tells_its_strength(room.kind) {
            let place = (right - 2.0, bottom - 2.0);
            let size = rounded(tile * 0.2).max(9.0);
            strength(canvas, place, size, room.power_percent);
        }
    }

    /// Hides all that isn't a room in sight.
    fn fog(&self, canvas: &mut Canvas, grid: &Grid, squares: &Squares<'_>) {
        for y in 0..self.layout.height {
            for x in 0..self.layout.width {
                let room = squares.get(&(x, y));
                if room.is_none_or(|room| !self.is_seen(room)) {
                    let corner = grid.point(f64::from(x), f64::from(y));
                    fog(canvas, corner, grid.tile, x * 31 + y * 17);
                }
            }
        }
    }
}

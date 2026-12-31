//! The colours of the Tower. The stone, the sky and the banner change with the look of a
//! floor, never the colour of a room: it is how a player finds their way.
use guild_rpg::tower::{
    choices::{RoomKind, Theme},
    map::Floor,
};

use crate::drawing::Ink;

pub const TEXT: Ink = Ink::of(0xede9f7);
pub const FAINT_TEXT: Ink = Ink::of(0xa79fbf);
pub const VIOLET: Ink = Ink::of(0x8b5cf6);
pub const GOLD: Ink = Ink::of(0xfbbf24);
pub const LIT_WINDOW: Ink = Ink::of(0xf4b860);
pub const DONE: Ink = Ink::of(0x4ade80);
pub const RED: Ink = Ink::of(0xef4444);
pub const NIGHT: Ink = STONE.sky_top;
pub const STAR: Ink = TEXT.faded(0.75);
pub const MORTAR: Ink = Ink::of(0x000000).faded(0.28);

pub struct Palette {
    pub sky_top: Ink,
    pub sky_bottom: Ink,
    pub stone: Ink,
    pub dark_stone: Ink,
    pub light_stone: Ink,
    pub floor: Ink,
    pub corridor: Ink,
    pub banner: Ink,
    pub torch: Ink,
    pub stars: u32,
}

pub const STONE: Palette = Palette {
    sky_top: Ink::of(0x0d0a1a),
    sky_bottom: Ink::of(0x221a3d),
    stone: Ink::of(0x4a4458),
    dark_stone: Ink::of(0x332e40),
    light_stone: Ink::of(0x5f5873),
    floor: Ink::of(0x2a2536),
    corridor: Ink::of(0x3b3450),
    banner: VIOLET,
    torch: Ink::of(0xf59e0b),
    stars: 70,
};

const MOSS: Palette = Palette {
    sky_top: Ink::of(0x0a1412),
    sky_bottom: Ink::of(0x1b2e2a),
    stone: Ink::of(0x445248),
    dark_stone: Ink::of(0x2e3a32),
    light_stone: Ink::of(0x5a6d5c),
    floor: Ink::of(0x243029),
    corridor: Ink::of(0x34463a),
    banner: Ink::of(0x22c55e),
    torch: Ink::of(0xf59e0b),
    stars: 60,
};

const CRYPT: Palette = Palette {
    sky_top: Ink::of(0x0c0a10),
    sky_bottom: Ink::of(0x1f1a26),
    stone: Ink::of(0x3f3a44),
    dark_stone: Ink::of(0x2a262e),
    light_stone: Ink::of(0x57505e),
    floor: Ink::of(0x221e27),
    corridor: Ink::of(0x332d3a),
    banner: Ink::of(0x94a3b8),
    torch: Ink::of(0xa3e635),
    stars: 45,
};

const ICE: Palette = Palette {
    sky_top: Ink::of(0x08121f),
    sky_bottom: Ink::of(0x1a2f4a),
    stone: Ink::of(0x566a80),
    dark_stone: Ink::of(0x3d4d61),
    light_stone: Ink::of(0x7b93ad),
    floor: Ink::of(0x243245),
    corridor: Ink::of(0x3a4d66),
    banner: Ink::of(0x38bdf8),
    torch: Ink::of(0x67e8f9),
    stars: 90,
};

const FORGE: Palette = Palette {
    sky_top: Ink::of(0x160806),
    sky_bottom: Ink::of(0x3a150c),
    stone: Ink::of(0x4d3a36),
    dark_stone: Ink::of(0x34261f),
    light_stone: Ink::of(0x6b4f45),
    floor: Ink::of(0x2b1f1b),
    corridor: Ink::of(0x45302a),
    banner: Ink::of(0xf97316),
    torch: RED,
    stars: 30,
};

const ARCANE: Palette = Palette {
    sky_top: Ink::of(0x0f0620),
    sky_bottom: Ink::of(0x2d1457),
    stone: Ink::of(0x4b3f6b),
    dark_stone: Ink::of(0x32294a),
    light_stone: Ink::of(0x66578f),
    floor: Ink::of(0x271f3d),
    corridor: Ink::of(0x3d3160),
    banner: Ink::of(0xe879f9),
    torch: Ink::of(0xc084fc),
    stars: 110,
};

const ABYSS: Palette = Palette {
    sky_top: Ink::of(0x020205),
    sky_bottom: Ink::of(0x0d0b1c),
    stone: Ink::of(0x2e2b3a),
    dark_stone: Ink::of(0x1d1b27),
    light_stone: Ink::of(0x403c52),
    floor: Ink::of(0x17151f),
    corridor: Ink::of(0x26233a),
    banner: Ink::of(0x6366f1),
    torch: Ink::of(0x818cf8),
    stars: 160,
};

/// The look of a floor at this height: a drawing may leave it to the height.
pub fn theme_at(theme: Theme, floor: i32) -> Theme {
    let usual = Floor::usual();
    Floor { theme, ..usual }.theme_at(floor)
}

/// The colours of a look. One that follows the height was settled before: it counts as
/// stone.
pub const fn palette_of(theme: Theme) -> &'static Palette {
    match theme {
        Theme::Auto | Theme::Stone => &STONE,
        Theme::Moss => &MOSS,
        Theme::Crypt => &CRYPT,
        Theme::Ice => &ICE,
        Theme::Forge => &FORGE,
        Theme::Arcane => &ARCANE,
        Theme::Abyss => &ABYSS,
    }
}

pub const fn color_of(kind: RoomKind) -> Ink {
    use RoomKind::*;
    Ink::of(match kind {
        Start | Entrance | Ambush | Wanderer => 0x94a3b8,
        Well | Empty => 0x64748b,
        Collapse => 0xfb923c,
        Toll => 0xfacc15,
        Fountain | Shrine => 0x38bdf8,
        Prisoner => 0xa3e635,
        Oracle => 0xc4b5fd,
        Monster => 0xef4444,
        Elite => 0xa855f7,
        Boss => 0xf59e0b,
        Stairs => 0x22d3ee,
        Exit => 0x34d399,
        Trial => 0xf43f5e,
        Gate => 0xc084fc,
        Seal => 0xa78bfa,
        WarpA | WarpB => 0x2dd4bf,
        Chest | Mimic => 0xeab308,
        Mercenary => 0x84cc16,
        Mentor => 0xf472b6,
        Trap => 0xdc2626,
        Campfire => 0xf97316,
        Merchant => 0x10b981,
        Event => 0xe879f9,
    })
}

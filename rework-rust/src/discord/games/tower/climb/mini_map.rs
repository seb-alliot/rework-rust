//! The floor in plain emojis, when it couldn't be drawn.
use guild_rpg::tower::{choices::RoomKind, engine::state::Place, map::Room};

use super::names::disguised;

/// The emojis of the bot are too long to write: a floor of twenty by twenty wouldn't fit in
/// a message.
pub(super) fn mini_map(place: &Place) -> String {
    let squares = place.layout.squares();
    let seen = place.layout.seen_from(&place.pos, &place.cleared);
    let glyph = |x: i32, y: i32| {
        let room = squares.get(&(x, y));
        // Under the fog, a room not seen yet is like a wall.
        let is_seen = |room: &&&Room| {
            let seen = seen.as_ref();
            seen.is_none_or(|seen| seen.contains(room.id.as_str()))
        };
        let Some(room) = room.filter(is_seen) else {
            return "⬛";
        };
        let is_plain = matches!(room.kind, RoomKind::Start | RoomKind::Empty);
        if room.id == place.pos {
            "🧍"
        } else if place.cleared.contains(&room.id) && !is_plain {
            "🟩"
        } else {
            glyph_of(room.kind)
        }
    };
    let rows = (0..place.layout.height).map(|y| {
        let row = (0..place.layout.width).map(|x| glyph(x, y));
        row.collect::<String>()
    });
    rows.collect::<Vec<String>>().join("\n")
}

fn glyph_of(room: RoomKind) -> &'static str {
    use RoomKind::*;
    match disguised(room) {
        Start => "🚪",
        Monster => "👹",
        Elite => "💀",
        Boss => "👑",
        Chest | Mimic => "💰",
        Campfire => "🔥",
        Merchant => "🛒",
        Shrine => "✨",
        Event => "？",
        Stairs => "⇧",
        Exit => "↑",
        Collapse => "⇡",
        Toll => "＄",
        Well => "◌",
        Entrance => "▽",
        Fountain => "≈",
        Prisoner => "Ｐ",
        Oracle => "◈",
        Trial => "Ｔ",
        Gate => "Ｇ",
        Seal => "◎",
        WarpA => "Ａ",
        WarpB => "Ｂ",
        Mercenary => "Ｍ",
        Mentor => "Ｌ",
        Trap => "▲",
        Ambush | Wanderer | Empty => "⬜",
    }
}

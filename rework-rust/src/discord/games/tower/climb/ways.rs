//! Between two rooms: the ways out of the one the player is in, the entrances of a floor,
//! or the doors of a climb without any map.
use base_discord::requests::messages::components::{Component, Style};
use discord_game_screens::Seat;
use guild_rpg::tower::{
    choices::RoomKind,
    engine::state::{ClimbState, Door, Move, Place, RoomInfo},
    map::{Direction, Room},
};

use super::{
    map_picture,
    mini_map::mini_map,
    names::{TowerNames, direction_icon, door_icon, room_icon, trait_icon},
    page::Page,
    status::{blessing_lines, steps_left},
};
use crate::home::{look::TowerLook, sheet::Sheet};

/// The ways shown, which is all a row holds.
const WAYS_SHOWN: usize = 5;

/// The ways out of a room, or the doors.
pub(super) async fn draw(page: &Page<'_>, sheet: &mut Sheet) -> Vec<Component> {
    let Some(place) = &page.climb.map else {
        return doors(page, sheet);
    };
    let seat = page.seat;
    let is_drawn = sheet.picture(map_picture::drawn(page, place).await);
    if !is_drawn {
        sheet.text(&mini_map(place));
    }
    sheet.lines(&blessing_lines(page));
    let ways = page.climb.moves.iter().take(WAYS_SHOWN);
    let ways: Vec<&Move> = ways.collect();
    let mut lines = vec![format!("### {}", seat.said("tower_moves_title"))];
    lines.extend(ways.iter().map(|way| way_line(seat, way, place)));
    sheet.lines(&lines);
    let mut rows = Vec::with_capacity(2);
    if !ways.is_empty() {
        // An exit still sealed is seen, and can't be taken.
        let locks = place.layout.locks(&place.cleared);
        let buttons = ways.iter().enumerate().map(|(at, way)| {
            let style = if way.is_cleared {
                Style::Secondary
            } else if way.kind.is_exit() {
                Style::Danger
            } else {
                Style::Primary
            };
            let icon = direction_icon(way.direction);
            page.act(&format!("d{at}"), style, icon, &seat.room(way.kind))
                .disabled(locks.hold(way.kind))
        });
        rows.push(Component::buttons(buttons.collect()));
    }
    rows.push(page.controls());
    rows
}

fn doors(page: &Page<'_>, sheet: &mut Sheet) -> Vec<Component> {
    let (seat, climb) = (page.seat, page.climb);
    sheet.lines(&blessing_lines(page));
    let mut lines = vec![format!("### {}", seat.said("tower_doors_title"))];
    lines.extend(climb.doors.iter().enumerate().map(|(at, door)| {
        let (icon, name) = (seat.icon(door_icon(*door)), seat.door(*door));
        let about = seat.door_about(*door);
        let known = climb.door_info.get(at);
        let known = known.map(|info| info_line(seat, info));
        let known = known.filter(|known| !known.is_empty());
        let known = known.map(|known| format!("\n-# {known}"));
        format!("{icon} **{name}** — {about}{}", known.unwrap_or_default())
    }));
    sheet.lines(&lines);
    let buttons = climb.doors.iter().enumerate().map(|(at, door)| {
        let style = if *door == Door::Boss {
            Style::Danger
        } else {
            Style::Primary
        };
        page.act(
            &format!("d{at}"),
            style,
            door_icon(*door),
            &seat.door(*door),
        )
    });
    vec![Component::buttons(buttons.collect()), page.controls()]
}

/// In front of several entrances, each one tells how many rooms stand before the exit.
pub(super) async fn entrances(page: &Page<'_>, place: &Place, sheet: &mut Sheet) -> Vec<Component> {
    let seat = page.seat;
    sheet.picture(map_picture::drawn(page, place).await);
    let exit = place.layout.exit();
    let entrances = (1..)
        .zip(&place.entry_choices)
        .map(|(number, id): (usize, _)| {
            let path = exit.and_then(|exit| place.layout.path(id, &exit.id));
            let name = seat.told("tower_entry_option", &[("n", &number)]);
            (name, path.map(|path| path.len()))
        });
    let entrances: Vec<(String, Option<usize>)> = entrances.collect();
    let mut lines = vec![
        format!("### {}", seat.said("tower_entry_title")),
        seat.said("tower_entry_desc"),
    ];
    let icon = seat.icon("rpgDoor");
    lines.extend(entrances.iter().map(|(name, rooms)| {
        let far = rooms.map_or_else(
            || "?".to_string(),
            |rooms| seat.told("tower_entry_distance", &[("rooms", &rooms)]),
        );
        format!("{icon} **{name}** — {far}")
    }));
    sheet.lines(&lines);
    let buttons = entrances.iter().enumerate().map(|(at, (name, rooms))| {
        let label = match rooms {
            Some(rooms) => format!("{name} · {rooms}"),
            None => name.clone(),
        };
        page.act(&format!("d{at}"), Style::Primary, "rpgDoor", &label)
    });
    vec![Component::buttons(buttons.collect()), page.controls()]
}

/// What is known of a room or a door before going in.
fn info_line(seat: &Seat<'_>, info: &RoomInfo) -> String {
    let traits = info.traits.iter().map(|one| {
        let icon = seat.icon(trait_icon(*one));
        format!("{icon} {}", seat.named("trait", one.name()))
    });
    let mut parts: Vec<String> = traits.collect();
    if let Some(mechanic) = info.mechanic {
        let name = seat.named("mechanic", mechanic.name());
        parts.push(format!("{} {name}", seat.icon("crown")));
    }
    if let Some(event) = info.event {
        let name = seat.named("event", event.name());
        parts.push(format!("{} {name}", seat.icon("rpgMap")));
    }
    parts.join(" · ")
}

/// An opponent made stronger or weaker by the drawing, and whether what it leaves follows.
/// `None` for the usual strength.
pub(super) fn power_line(seat: &Seat<'_>, power: f64, is_rewarded: bool) -> Option<String> {
    if power == 1.0 {
        return None;
    }
    let factor = format!("×{power}");
    let told = |text: &str| seat.told(text, &[("factor", &factor)]);
    let mut line = if power > 1.0 {
        format!("{} {}", seat.icon("warning"), told("tower_room_power_up"))
    } else {
        told("tower_room_power_down")
    };
    if is_rewarded {
        line = format!("{line} · {}", told("tower_room_power_reward"));
    }
    Some(line)
}

/// How far an exit is from opening, `None` for the rooms nothing holds shut.
fn exit_status(seat: &Seat<'_>, room: &Room, place: &Place) -> Option<String> {
    let locks = place.layout.locks(&place.cleared);
    Some(match room.kind {
        RoomKind::Collapse => match steps_left(place, room) {
            0 => seat.said("tower_exit_collapsed"),
            steps => seat.told("tower_exit_collapse_left", &[("steps", &steps)]),
        },
        RoomKind::Toll => seat.told(
            "tower_exit_toll",
            &[("gold", &room.toll_gold), ("coin", &seat.coin())],
        ),
        RoomKind::Stairs if locks.hold(room.kind) => seat.told(
            "tower_exit_stairs_locked",
            &[("found", &locks.keys_found), ("needed", &locks.keys_needed)],
        ),
        RoomKind::Gate if locks.hold(room.kind) => seat.told(
            "tower_exit_gate_locked",
            &[("lit", &locks.seals_lit), ("needed", &locks.seals_needed)],
        ),
        RoomKind::Stairs | RoomKind::Gate => seat.said("tower_exit_open"),
        _ => return None,
    })
}

fn way_line(seat: &Seat<'_>, way: &Move, place: &Place) -> String {
    let room = place.layout.room(&way.room_id);
    let is_conquered = place.conquered.contains(&way.room_id);
    let status = if way.direction == Direction::Warp {
        // Through a portal, one goes to another side of the floor.
        seat.said("tower_move_warp")
    } else if is_conquered {
        format!("*{}*", seat.said("tower_room_conquered"))
    } else if way.is_cleared {
        format!("*{}*", seat.said("tower_room_visited"))
    } else {
        seat.room_about(way.kind, room.map_or(3, |room| room.waves))
    };
    let more = match room {
        Some(room) if !way.is_cleared && !is_conquered => details(seat, way, room, place),
        _ => String::new(),
    };
    // A wandering monster stands in the room: it is seen before going in.
    let is_guarded = place.wanderers.iter().any(|foe| foe.pos == way.room_id);
    let wanderer = if is_guarded {
        let told = seat.said("tower_room_wanderer_here");
        format!("\n-# {} **{told}**", seat.icon("warning"))
    } else {
        String::new()
    };
    let direction = seat.icon(direction_icon(way.direction));
    let icon = seat.icon(room_icon(way.kind));
    let name = seat.room(way.kind);
    format!("{direction} {icon} **{name}** — {status}{more}{wanderer}")
}

/// What is known of a room not done yet, on a line of its own.
fn details(seat: &Seat<'_>, way: &Move, room: &Room, place: &Place) -> String {
    // A mimic and an ambush pass for something else: anything told here would give them
    // away. Stairs still standing say nothing of who would hold them.
    let is_trap = matches!(way.kind, RoomKind::Mimic | RoomKind::Ambush);
    let is_silent = is_trap || (way.kind == RoomKind::Collapse && steps_left(place, room) > 0);
    let with_icon = |icon: &str, text: &str| format!("{} {}", seat.icon(icon), seat.said(text));
    let mut parts = Vec::new();
    if let Some(info) = place.rooms.get(&way.room_id).filter(|_| !is_silent) {
        parts.push(info_line(seat, info));
    }
    parts.extend(exit_status(seat, room, place));
    if room.has_key {
        parts.push(with_icon("rpgKey", "tower_room_holds_key"));
    }
    if !is_trap
        && place
            .ghosts
            .iter()
            .any(|ghost| ghost.room_id == way.room_id)
    {
        parts.push(with_icon("rpgBoss", "tower_room_ghost"));
    }
    let path = place.oracle_path.as_deref().unwrap_or_default();
    if path.contains(&way.room_id) {
        parts.push(with_icon("star", "tower_room_oracle_path"));
    }
    if !is_silent {
        let power = f64::from(room.power_percent) / 100.0;
        parts.extend(power_line(seat, power, room.power_reward));
    }
    parts.retain(|part| !part.is_empty());
    if parts.is_empty() {
        return String::new();
    }
    format!("\n-# {}", parts.join(" · "))
}

/// Where the player may go now, not done yet: the entrances, or the rooms beside.
pub(super) fn targets(climb: &ClimbState, entrances: &[String]) -> Vec<String> {
    if !entrances.is_empty() {
        return entrances.to_vec();
    }
    let ways = climb.moves.iter().filter(|way| !way.is_cleared);
    ways.map(|way| way.room_id.clone()).collect()
}

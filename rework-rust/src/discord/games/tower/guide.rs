//! What each room of the Tower does, a family of rooms on each page, then the signs of the
//! map and the moods of the floors.
use runique::prelude::tokio;

use crate::{
    climb::names::{TowerNames, disguised},
    home::{
        look::TowerLook,
        pictures::{self, LegendEntry, LegendPicture, Marker, Sign, TowerPicture},
        sheet::Sheet,
    },
};
use base_discord::requests::messages::components::{Component, Style};
use discord_game_screens::{Panel, Route, Screen, Seat, Tower, View, icons::colors};
use discord_shared::checks::failures::Failed;
use guild_economy::tower::climbs::{Climbing, HiddenRoom, PlayedTower};
use guild_progression::{players::Playing, refusals::Stopped};
use guild_rpg::tower::choices::{
    Mood,
    RoomKind::{self, *},
};

pub const GUIDE: &str = "guide";

const PATHS: &[RoomKind] = &[
    Start, Well, Entrance, Boss, Stairs, Gate, Seal, Exit, Collapse, Toll, WarpA,
];
const FIGHTS: &[RoomKind] = &[
    Monster, Elite, Trial, Prisoner, Trap, Mimic, Ambush, Wanderer,
];
const HELP: &[RoomKind] = &[
    Chest, Campfire, Shrine, Merchant, Mercenary, Mentor, Oracle, Fountain, Event, Empty,
];

/// The signs of the map, by the name their texts have.
const MARKERS: [(Marker, &str); 12] = [
    (Marker::Pawn, "tower_guide_marker_pawn"),
    (Marker::Target, "tower_guide_marker_target"),
    (Marker::Cleared, "tower_guide_marker_cleared"),
    (Marker::Key, "tower_guide_marker_key"),
    (Marker::Badge, "tower_guide_marker_badge"),
    (Marker::Power, "tower_guide_marker_power"),
    (Marker::Wanderer, "tower_guide_marker_wanderer"),
    (Marker::Path, "tower_guide_marker_path"),
    (Marker::Pennant, "tower_guide_marker_pennant"),
    (Marker::Fog, "tower_guide_fog"),
    (Marker::Fire, "tower_guide_marker_fire"),
    (Marker::Record, "tower_guide_marker_record"),
];

/// What a page is about.
#[derive(Clone, Copy)]
enum About {
    Rooms(&'static [RoomKind]),
    Markers,
    Moods,
}

/// The pages, with the key of their title.
const PAGES: [(&str, About); 5] = [
    ("tower_guide_page_paths", About::Rooms(PATHS)),
    ("tower_guide_page_fights", About::Rooms(FIGHTS)),
    ("tower_guide_page_help", About::Rooms(HELP)),
    ("tower_guide_page_markers", About::Markers),
    ("tower_guide_page_modifiers", About::Moods),
];

/// `false` for a button that isn't about the guide.
pub async fn pressed(seat: &Seat<'_>, route: &Route<'_>) -> Result<bool, Failed> {
    if route.action != GUIDE {
        return Ok(false);
    }
    let page = usize::try_from(route.number(0)).unwrap_or(0);
    let page = Ord::min(page, PAGES.len() - 1);
    GuideScreen { page }.show(seat).await?;
    Ok(true)
}

struct GuideScreen {
    page: usize,
}

/// Something the guide explains; without a sign for what the map doesn't show.
struct Explained {
    name: String,
    about: String,
    sign: Option<Sign>,
}

/// The trapped room this is, whose guide only opens once the player fell into it.
fn trapped(room: RoomKind) -> Option<HiddenRoom> {
    Some(match room {
        Mimic => HiddenRoom::Mimic,
        Ambush => HiddenRoom::Ambush,
        Wanderer => HiddenRoom::Wanderer,
        _ => return None,
    })
}

fn explained(seat: &Seat<'_>, room: RoomKind, met: &[HiddenRoom]) -> Explained {
    let Some(trap) = trapped(room) else {
        // Both ends of a portal are read together.
        let name = if room == WarpA {
            seat.said("tower_guide_warps")
        } else {
            seat.room(room)
        };
        return Explained {
            name,
            about: seat.room_about(room, WAVES),
            sign: Some(Sign::Room(room)),
        };
    };
    if met.contains(&trap) {
        let looks_like = disguised(room);
        Explained {
            name: seat.trapped_room(trap),
            about: seat.about("guide", trap.name()),
            sign: Some(Sign::Trapped { room, looks_like }),
        }
    } else {
        Explained {
            name: "???".to_string(),
            about: format!("*{}*", seat.said("tower_guide_locked")),
            sign: Some(Sign::Locked(room)),
        }
    }
}

/// The waves of a trial nobody changed.
const WAVES: i32 = 3;

/// What a page explains, and the line under it.
fn page_of(seat: &Seat<'_>, about: About, met: &[HiddenRoom]) -> (Vec<Explained>, Option<String>) {
    match about {
        About::Rooms(rooms) => {
            let traps = rooms.iter().filter_map(|room| trapped(*room));
            let traps: Vec<HiddenRoom> = traps.collect();
            let found = traps.iter().filter(|trap| met.contains(trap)).count();
            let footer = (!traps.is_empty()).then(|| {
                seat.told(
                    "tower_guide_hidden_count",
                    &[("found", &found), ("total", &traps.len())],
                )
            });
            let rooms = rooms.iter().map(|room| explained(seat, *room, met));
            (rooms.collect(), footer)
        }
        About::Markers => {
            let markers = MARKERS.into_iter().map(|(marker, text)| Explained {
                name: seat.said(text),
                about: seat.said(&format!("{text}_desc")),
                sign: Some(Sign::Marker(marker)),
            });
            (markers.collect(), None)
        }
        About::Moods => {
            let moods = Mood::ALL.into_iter().filter(|mood| *mood != Mood::None);
            let moods = moods.map(|mood| Explained {
                name: seat.mood(mood),
                about: seat.mood_about(mood),
                sign: None,
            });
            let footer = seat.said("tower_guide_ambience_footer");
            (moods.collect(), Some(footer))
        }
    }
}

impl Screen for GuideScreen {
    async fn draw(&self, seat: &Seat<'_>) -> Result<View, Stopped> {
        let (tower, met) = tokio::try_join!(
            PlayedTower::of_server(seat.db(), seat.guild_id()),
            seat.hidden_rooms(),
        )?;
        let (title, about) = PAGES[self.page];
        let title = seat.said(title);
        let (explained, footer) = page_of(seat, about, &met);

        let mut sheet = Sheet::new(colors::COMBAT);
        let guide = format!("{} · {title}", seat.said("tower_guide_title"));
        sheet.lines(&[
            seat.header(&tower.rules(), &guide),
            format!("-# {}", seat.said("tower_guide_intro")),
        ]);
        let signs = explained.iter().filter_map(|one| {
            Some(LegendEntry {
                label: one.name.clone(),
                sign: one.sign?,
            })
        });
        let entries: Vec<LegendEntry> = signs.collect();
        if !entries.is_empty() {
            let legend = LegendPicture { title, entries };
            sheet.picture(pictures::drawn(TowerPicture::Legend(legend)).await);
        }
        sheet.separator();
        let lines = explained.iter();
        let mut lines: Vec<String> = lines
            .map(|one| format!("**{}**\n-# {}", one.name, one.about))
            .collect();
        if let Some(footer) = footer {
            lines.push(format!("\n-# {footer}"));
        }
        sheet.lines(&lines);

        let pages = PAGES.iter().enumerate().map(|(at, (title, _))| {
            let is_here = at == self.page;
            let style = if is_here {
                Style::Primary
            } else {
                Style::Secondary
            };
            let label = seat.said(title);
            seat.labelled(style, ("", &label), GUIDE, &[&at.to_string()])
                .disabled(is_here)
        });
        Ok(sheet.into_view(vec![
            Component::buttons(pages.collect()),
            Tower::home_row(seat),
        ]))
    }
}

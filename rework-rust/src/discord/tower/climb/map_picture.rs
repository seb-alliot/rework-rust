//! The picture of the floor the player is on: what it shows, and what it keeps hidden.
use std::{
    sync::{Mutex, PoisonError},
    time::{Duration, Instant},
};

use runique::prelude::*;

use super::{names::TowerNames, page::Page, ways::targets};
use crate::home::{
    look::TowerLook,
    pictures::{self, FloorPicture, Rung, RungPlace, TowerPicture},
};
use base_discord::requests::attached_files::AttachedFile;
use base_discord_people::present_members::known_members;
use discord_game_screens::Seat;
use entities_games::rpg_tower_profile::{Column, Entity as Climbers};
use guild_economy::tower::climbs::Mode;
use guild_progression::players::Playing;
use guild_rpg::tower::{
    choices::{FloorsAfter, RoomKind, Theme},
    engine::state::{Phase, Place},
    map::{Floor, drawn_floors, played_card},
};

/// The floors shown over the player, and under them.
const FLOORS_AROUND: i32 = 2;
/// The record is shown at every step: it is read once in a while.
const READ_AGAIN_AFTER: Duration = Duration::from_secs(60);
const MOST_SERVERS: usize = 1_000;
/// Only their name is asked for.
const SMALLEST_PICTURE: u16 = 16;

/// The best floor anybody ever reached on a server, and by whom.
#[derive(Clone)]
struct Record {
    floor: i32,
    /// Empty for somebody nothing is known of.
    name: String,
}

type Records = HashMap<String, (Instant, Option<Record>)>;

static RECORDS: LazyLock<Mutex<Records>> = LazyLock::new(Mutex::default);

pub(super) async fn drawn(page: &Page<'_>, place: &Place) -> Option<AttachedFile> {
    // Only the classic climbs make the record: elsewhere it means nothing.
    let record = if page.under_way.mode() == Mode::Classic {
        record(page.seat).await
    } else {
        None
    };
    let picture = floor_picture(page, place, record.as_ref());
    pictures::drawn(TowerPicture::Floor(Box::new(picture))).await
}

fn floor_picture(page: &Page<'_>, place: &Place, record: Option<&Record>) -> FloorPicture {
    let (seat, floor, layout) = (page.seat, page.under_way.run.floor, &place.layout);
    let entrances: &[String] = if page.climb.phase == Phase::Entry {
        &place.entry_choices
    } else {
        &[]
    };
    // An oracle shows it all; in front of the entrances, only they are seen in the fog.
    let seen = if place.is_revealed {
        None
    } else if !entrances.is_empty() && layout.is_hidden() {
        Some(entrances.to_vec())
    } else {
        let seen = layout.seen_from(&place.pos, &place.cleared);
        seen.map(|seen| seen.into_iter().map(str::to_string).collect())
    };
    let is_trap = |id: &str| {
        use RoomKind::{Ambush, Mimic, Wanderer};
        let room = layout.room(id);
        room.is_some_and(|room| matches!(room.kind, Mimic | Ambush | Wanderer))
    };
    let badges = place.rooms.iter().filter(|(id, _)| !is_trap(id));
    let badges = badges.map(|(id, info)| {
        let count = info.traits.len() + usize::from(info.mechanic.is_some());
        (id.clone(), count)
    });
    let keys = layout.rooms.iter().filter(|room| room.has_key);
    let keys = keys.filter(|room| !place.cleared.contains(&room.id));
    let mood = seat.mood(layout.mood);
    let title = seat.floor_title(floor, &layout.name);
    FloorPicture {
        title: if mood.is_empty() {
            title
        } else {
            format!("{title} · {mood}")
        },
        floor,
        place: place.pos.clone(),
        cleared: place.cleared.clone(),
        targets: targets(page.climb, entrances),
        ladder: ladder(page, layout, record.map(|record| record.floor)),
        record: record.map(|record| record_label(seat, record)),
        seen,
        badges: badges.filter(|(_, count)| *count > 0).collect(),
        keys: keys.map(|room| room.id.clone()).collect(),
        wanderers: place.wanderers.iter().map(|foe| foe.pos.clone()).collect(),
        path: place.oracle_path.clone().unwrap_or_default(),
        conquered: place.conquered.clone(),
        fire: place.fire.clone().unwrap_or_default(),
        layout: layout.clone(),
    }
}

fn record_label(seat: &Seat<'_>, record: &Record) -> String {
    let floor = &record.floor;
    if record.name.is_empty() {
        seat.told("tower_ladder_record", &[("floor", floor)])
    } else {
        let values: [(&str, &dyn std::fmt::Display); 2] =
            [("floor", floor), ("name", &record.name)];
        seat.told("tower_ladder_record_named", &values)
    }
}

/// The floors around the player, from the highest.
fn ladder(page: &Page<'_>, here: &Floor, record: Option<i32>) -> Vec<Rung> {
    let floor = page.under_way.run.floor;
    let lowest = Ord::max(1, floor - FLOORS_AROUND);
    let rungs = (lowest..=floor + FLOORS_AROUND).rev().map(|height| {
        let layout = if height == floor {
            Some(here)
        } else {
            drawing_at(page, height)
        };
        let name = layout.map_or("", |layout| layout.name.as_str());
        Rung {
            floor: height,
            label: page.seat.floor_title(height, name),
            place: match height.cmp(&floor) {
                std::cmp::Ordering::Less => RungPlace::Below,
                std::cmp::Ordering::Equal => RungPlace::Here,
                std::cmp::Ordering::Greater => RungPlace::Above,
            },
            theme: layout.map_or(Theme::Auto, |layout| layout.theme),
            is_record: record == Some(height),
        }
    });
    rungs.collect()
}

/// The drawing a floor of this climb comes from, `None` for a generated one.
// Bot: past the last drawing, it named the floor after the one a loop would give, even on a
// server that generates them.
fn drawing_at<'a>(page: &'a Page<'_>, floor: i32) -> Option<&'a Floor> {
    let under_way = page.under_way;
    // The climb of the day only has generated floors.
    if under_way.mode() == Mode::Daily {
        return None;
    }
    let drawings = under_way.tower.floors.as_slice();
    let is_generated = page.climb.rules.as_ref().is_some_and(|rules| {
        let drawn = i32::try_from(drawn_floors(drawings)).unwrap_or(i32::MAX);
        rules.floors_after == FloorsAfter::Generate && floor > drawn
    });
    if is_generated {
        return None;
    }
    let card = played_card(drawings, floor, page.climb.seed)?;
    drawings.get(card)
}

/// The climb is shown all the same when it can't be read.
async fn record(seat: &Seat<'_>) -> Option<Record> {
    let data_id = seat.data_id();
    if let Some((read_at, record)) = known(data_id)
        && read_at.elapsed() < READ_AGAIN_AFTER
    {
        return record;
    }
    let record = match read_record(seat).await {
        Ok(record) => record,
        Err(error) => {
            tracing::warn!(%error, data_id, "record de la Tour non lu");
            return None;
        }
    };
    let mut records = RECORDS.lock().unwrap_or_else(PoisonError::into_inner);
    if records.len() >= MOST_SERVERS {
        records.retain(|_, (read_at, _)| read_at.elapsed() < READ_AGAIN_AFTER);
    }
    records.insert(data_id.to_string(), (Instant::now(), record.clone()));
    record
}

fn known(data_id: &str) -> Option<(Instant, Option<Record>)> {
    let records = RECORDS.lock().unwrap_or_else(PoisonError::into_inner);
    records.get(data_id).cloned()
}

async fn read_record(seat: &Seat<'_>) -> Result<Option<Record>, DbErr> {
    let db = seat.db();
    let best: Option<(String, i32)> = search!(Climbers =>
        GuildId eq seat.data_id(), BestFloorAllTime gt 0, desc BestFloorAllTime, asc CreatedAt)
    .into_select()
    .select_only()
    .columns([Column::UserId, Column::BestFloorAllTime])
    .limit(1)
    .into_tuple()
    .one(db)
    .await?;
    let Some((user_id, floor)) = best else {
        return Ok(None);
    };
    let known = known_members(db, seat.guild_id(), &[&user_id], SMALLEST_PICTURE).await?;
    let known = known.get(&user_id);
    let name = known.and_then(|known| known.shown_name().or_else(|| known.name()));
    Ok(Some(Record {
        floor,
        name: name.unwrap_or_default().to_string(),
    }))
}

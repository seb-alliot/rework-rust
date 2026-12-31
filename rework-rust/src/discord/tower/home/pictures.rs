//! The pictures of the Tower, asked for in one place: [`drawn`]. What they show is ready
//! here, in the language of the reader; `guild_rpg_pictures` draws it.
use runique::prelude::ADb;

use super::look::TowerLook;
use base_discord::requests::attached_files::AttachedFile;
use discord_game_screens::Seat;
use discord_shared::language::said_with;
use guild_core::language::spoken_on;
use guild_economy::tower::climbs::record::{NewRecord, PICTURE_NAME};
pub use guild_rpg_pictures::{
    tower_floor::{FloorPicture, Rung, RungPlace},
    tower_legend::{LegendEntry, LegendPicture, Marker, Sign},
    tower_shaft::{ShaftPicture, TowerPanel},
};

/// The floors a tower seen from the front shows over the one it is about, and under it.
const FLOORS_ABOVE: i32 = 3;
const FLOORS_BELOW: i32 = 2;

pub enum TowerPicture {
    Floor(Box<FloorPicture>),
    Shaft(ShaftPicture),
    Legend(LegendPicture),
}

/// The picture, ready to be sent; `None` when it can't be drawn, and the screen does
/// without it.
pub async fn drawn(picture: TowerPicture) -> Option<AttachedFile> {
    let content = png(picture).await?;
    Some(AttachedFile {
        name: PICTURE_NAME.to_string(),
        content: content.into(),
    })
}

async fn png(picture: TowerPicture) -> Option<Vec<u8>> {
    match picture {
        TowerPicture::Floor(floor) => floor.draw().await,
        TowerPicture::Shaft(shaft) => shaft.draw().await,
        TowerPicture::Legend(legend) => legend.draw().await,
    }
}

/// The tower with `floor` lit, and `panel` beside it.
pub async fn of_shaft(
    seat: &Seat<'_>,
    (title, floor, boss_every): (&str, i32, i32),
    panel: Option<TowerPanel>,
) -> Option<AttachedFile> {
    let floor = Ord::max(1, floor);
    drawn(TowerPicture::Shaft(ShaftPicture {
        title: title.to_string(),
        labels: labels_around(floor, |floor| seat.floor_title(floor, "")),
        floor,
        boss_every,
        panel,
    }))
    .await
}

fn labels_around(floor: i32, label_of: impl Fn(i32) -> String) -> Vec<String> {
    let shown = (floor - FLOORS_BELOW..=floor + FLOORS_ABOVE).rev();
    shown
        .map(|floor| {
            if floor < 1 {
                String::new()
            } else {
                label_of(floor)
            }
        })
        .collect()
}

/// Announces a record with its picture, in the language of its server.
pub async fn announce(db: &ADb, record: &NewRecord) {
    let lang = spoken_on(db, &record.guild_id).await;
    let floor = Ord::max(1, record.floors);
    let labels = labels_around(floor, |floor| {
        said_with(lang, "tower_floor", &[("floor", &floor.to_string())])
    });
    let picture = png(TowerPicture::Shaft(ShaftPicture {
        title: record.name.clone(),
        floor,
        boss_every: record.boss_every,
        labels,
        panel: None,
    }));
    record.announce(db, picture.await).await;
}

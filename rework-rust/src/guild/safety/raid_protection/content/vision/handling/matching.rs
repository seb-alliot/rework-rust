//! Looks for the pictures of a message in the catalogue: the same file, the same picture
//! changed a little, or one shown inside another.
// Bot: visionService.ts, `findVisionMatch`, `matchImage`.
use runique::{prelude::*, sea_orm::Condition, tokio::task::spawn_blocking};

use crate::content::vision::{
    handling::pictures::Picture,
    known_pictures::catalogue::{self, Entry, OfServer, Row},
    recognition::{
        comparison::{Likeness, compare},
        windows,
    },
};
use base_database::data_server::data_server;
use entities_protection::{scam_image_hash as image, vision_list::Model as List};

#[derive(Clone, Copy, Debug, PartialEq)]
pub enum How {
    SameFile,
    SamePicture,
    /// Shown inside the picture received; never certain.
    Inside,
}

pub struct Match {
    pub picture: Arc<Picture>,
    pub(in crate::content::vision) entry: Arc<Entry>,
    /// The list of the server it is in.
    pub list: Option<List>,
    pub how: How,
    pub likeness: Likeness,
}

impl Match {
    pub fn entry_id(&self) -> &str {
        &self.entry.id
    }

    /// Whether the server refuses it by itself, instead of all of them.
    pub fn is_of_server(&self) -> bool {
        self.entry.guild_id.is_some()
    }

    /// The likeness in percent, as it is shown.
    pub fn percent(&self) -> String {
        (self.likeness.similarity() * 100.0).round().to_string()
    }
}

/// An entry, how it was found and how close it is.
type Found = (Arc<Entry>, How, Likeness);

/// What the very same file already got.
enum SameFile {
    Allowed,
    Refused(Arc<Entry>),
    Unknown,
}

/// The first certain match, else the closest.
pub async fn find(
    db: &ADb,
    guild_id: &str,
    pictures: &[Arc<Picture>],
) -> Result<Option<Match>, DbErr> {
    if pictures.is_empty() {
        return Ok(None);
    }
    let data_id = data_server(db, guild_id).await;
    let (server, everywhere) = tokio::try_join!(
        catalogue::of_server(db, &data_id),
        catalogue::everywhere(db),
    )?;
    let mut best: Option<(Found, &Arc<Picture>)> = None;
    for picture in pictures {
        let found = match same_file(db, &data_id, &server, picture).await? {
            SameFile::Allowed => None,
            SameFile::Refused(entry) => Some((entry, How::SameFile, Likeness::EXACT)),
            SameFile::Unknown => {
                let (picture, server) = (Arc::clone(picture), Arc::clone(&server));
                let everywhere = Arc::clone(&everywhere);
                let looking = spawn_blocking(move || closest(&picture, &server, &everywhere));
                looking.await.ok().flatten()
            }
        };
        let Some(found) = found else {
            continue;
        };
        let likeness = found.2;
        let is_closer = best
            .as_ref()
            .is_none_or(|(best, _)| likeness.distance < best.2.distance);
        if likeness.is_certain || is_closer {
            best = Some((found, picture));
        }
        if likeness.is_certain {
            break;
        }
    }
    Ok(best.map(|((entry, how, likeness), picture)| {
        let list = entry.list_id.as_ref();
        Match {
            picture: Arc::clone(picture),
            list: list.and_then(|id| server.lists.get(id)).cloned(),
            entry,
            how,
            likeness,
        }
    }))
}

async fn same_file(
    db: &ADb,
    data_id: &str,
    server: &OfServer,
    picture: &Picture,
) -> Result<SameFile, DbErr> {
    let here_or_everywhere = Condition::any()
        .add(image::Column::GuildId.eq(data_id))
        .add(image::Column::GuildId.is_null());
    let rows = image::Entity::find()
        .filter(image::Column::Hash.eq(picture.sha256.as_str()))
        .filter(here_or_everywhere)
        .into_partial_model::<Row>()
        .all(db)
        .await?;
    let mut entries: Vec<Entry> = rows.into_iter().map(Entry::from).collect();
    entries.retain(|entry| server.uses(entry));
    if entries
        .iter()
        .any(|entry| entry.is_allowed && entry.guild_id.is_some())
    {
        return Ok(SameFile::Allowed);
    }
    let refused = entries.into_iter().find(|entry| !entry.is_allowed);
    let refused = refused.map(|entry| SameFile::Refused(Arc::new(entry)));
    Ok(refused.unwrap_or(SameFile::Unknown))
}

/// Takes a while: called away from the messages.
fn closest(picture: &Picture, server: &OfServer, everywhere: &[Arc<Entry>]) -> Option<Found> {
    let mut best: Option<Found> = None;
    let mut is_allowed = false;
    for entry in server.entries.iter().chain(everywhere) {
        let print = entry.fingerprint.as_ref();
        let Some(likeness) = print.and_then(|known| compare(&picture.fingerprint, known)) else {
            continue;
        };
        if entry.is_allowed {
            is_allowed |= likeness.is_certain;
        } else {
            keep_closer(&mut best, entry, How::SamePicture, likeness);
        }
    }
    // The staff already judged it harmless.
    if is_allowed {
        return None;
    }
    if best.is_some() || server.in_windows.is_empty() {
        return best;
    }
    let windows = windows::windows_of(&picture.grey, &server.shapes);
    for entry in &server.in_windows {
        let print = entry.fingerprint.as_ref();
        if let Some(likeness) = print.and_then(|known| windows::find(&windows, known)) {
            keep_closer(&mut best, entry, How::Inside, likeness);
        }
    }
    best
}

fn keep_closer(best: &mut Option<Found>, entry: &Arc<Entry>, how: How, likeness: Likeness) {
    let is_closer = best
        .as_ref()
        .is_none_or(|(_, _, best)| likeness.distance < best.distance);
    if is_closer {
        *best = Some((Arc::clone(entry), how, likeness));
    }
}

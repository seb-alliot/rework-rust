//! The emojis and the stickers seen for the first time, written with what was counted. One
//! already in the database stays as it is.
use std::{
    mem,
    sync::{Mutex, MutexGuard, PoisonError},
};

use runique::prelude::*;

use super::servers;
use base_database::db::now;
use base_writing::{format::is_discord_id, sent_values::cut_text};
use entities_measures::discord_asset_source::{ActiveModel, Entity};

/// Past it, those already seen are forgotten: they are written again for nothing.
const MOST_SEEN: usize = 200_000;
const LINES: usize = 500;
const LONGEST_NAME: usize = 64;

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum Kind {
    Emoji,
    Sticker,
}

pub struct Sighting {
    pub kind: Kind,
    pub id: String,
    pub name: String,
    pub is_animated: bool,
    /// The server it was seen on, when it is one of its own.
    pub owner: Option<u64>,
    /// Given to everyone by Discord.
    pub is_official: bool,
}

#[derive(Default)]
struct Noted {
    seen: HashSet<String>,
    waiting: Vec<Sighting>,
}

static NOTED: LazyLock<Mutex<Noted>> = LazyLock::new(Mutex::default);

fn noted() -> MutexGuard<'static, Noted> {
    NOTED.lock().unwrap_or_else(PoisonError::into_inner)
}

pub fn note(sightings: Vec<Sighting>) {
    if sightings.is_empty() {
        return;
    }
    let mut noted = noted();
    for sighting in sightings {
        if !is_discord_id(&sighting.id) || noted.seen.contains(&sighting.id) {
            continue;
        }
        if noted.seen.len() >= MOST_SEEN {
            noted.seen.clear();
        }
        noted.seen.insert(sighting.id.clone());
        noted.waiting.push(sighting);
    }
}

/// What the database can't take now waits for the next time.
pub async fn write_noted(db: &ADb) {
    let mut left = mem::take(&mut noted().waiting);
    while !left.is_empty() {
        let part = &left[..Ord::min(left.len(), LINES)];
        let written = Entity::insert_many(part.iter().map(row))
            .on_conflict_do_nothing()
            .exec_without_returning(db)
            .await;
        if let Err(error) = written {
            tracing::warn!(%error, "provenances non enregistrées, gardées pour la prochaine fois");
            let mut noted = noted();
            // Forgotten meanwhile, one may wait twice: the second is passed over.
            let room = MOST_SEEN.saturating_sub(noted.waiting.len());
            noted.waiting.extend(left.into_iter().take(room));
            return;
        }
        let done = part.len();
        left.drain(..done);
    }
}

fn row(sighting: &Sighting) -> ActiveModel {
    let owner = match (sighting.owner, sighting.kind) {
        (Some(owner), _) => servers::known(owner),
        (None, Kind::Emoji) => servers::owner_of_emoji(&sighting.id),
        (None, Kind::Sticker) => None,
    };
    let is_resolved = owner.is_some() || sighting.is_official;
    let (source_id, source_name, source_icon) = match owner {
        Some(owner) => (Some(owner.id.to_string()), Some(owner.name), owner.icon),
        None => (None, None, None),
    };
    let kind = match sighting.kind {
        Kind::Emoji => "emoji",
        Kind::Sticker => "sticker",
    };
    let status = if is_resolved { "resolved" } else { "pending" };
    ActiveModel {
        id: Set(sighting.id.clone()),
        kind: Set(kind.to_string()),
        name: Set(Some(cut_text(&sighting.name, LONGEST_NAME).to_string())),
        animated: Set(sighting.is_animated),
        source_guild_id: Set(source_id),
        source_guild_name: Set(source_name),
        source_guild_icon: Set(source_icon),
        status: Set(status.to_string()),
        checked_at: Set(is_resolved.then(now)),
        updated_at: Set(now()),
        ..Default::default()
    }
}

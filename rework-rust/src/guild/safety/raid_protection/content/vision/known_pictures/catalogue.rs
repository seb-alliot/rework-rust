//! The pictures refused, on a server or everywhere, kept in memory for a few minutes: each
//! picture posted is compared with all of them.
// Bot: visionService.ts, `loadGuildCatalog`, `loadGlobalEntries`.
use std::{
    sync::{Mutex, MutexGuard},
    time::Instant,
};

use runique::{
    prelude::*,
    sea_orm::{DerivePartialModel, Select},
    tokio::task::spawn_blocking,
};

use crate::content::vision::{
    BLOCKED,
    known_pictures::seed,
    recognition::{fingerprint::Fingerprint, windows},
};
use base_database::data_server::data_server;
use base_locks::LockAnyway;
use entities_protection::{scam_image_hash as image, vision_list as list};

const FRESH_FOR: Duration = Duration::from_secs(5 * 60);
const MOST_EVERYWHERE: u64 = 20_000;
const MOST_OF_A_SERVER: u64 = 10_000;
/// Those looked for inside the other pictures, which takes longer.
const MOST_IN_WINDOWS: usize = 400;
const MOST_SHAPES: usize = 2;

pub(in crate::content::vision) struct Entry {
    pub id: String,
    /// `None` for one every server refuses.
    pub guild_id: Option<String>,
    pub list_id: Option<String>,
    /// What it is a variant of.
    pub parent_id: Option<String>,
    /// The staff cleared it: never pointed at again.
    pub is_allowed: bool,
    /// The oldest have none: only the very same file tells them.
    pub fingerprint: Option<Fingerprint>,
}

/// An entry as the database has it.
#[derive(DerivePartialModel)]
#[sea_orm(entity = "image::Entity")]
pub(in crate::content::vision) struct Row {
    id: String,
    guild_id: Option<String>,
    list_id: Option<String>,
    parent_id: Option<String>,
    status: String,
    fingerprint: Option<String>,
}

impl From<Row> for Entry {
    fn from(row: Row) -> Self {
        Self {
            id: row.id,
            guild_id: row.guild_id,
            list_id: row.list_id,
            parent_id: row.parent_id,
            is_allowed: row.status == "ALLOWED",
            fingerprint: row.fingerprint.as_deref().and_then(Fingerprint::read),
        }
    }
}

type Entries = Arc<Vec<Arc<Entry>>>;

#[derive(Default)]
pub(in crate::content::vision) struct OfServer {
    pub entries: Entries,
    /// Those also looked for inside the pictures, and the shapes they have.
    pub in_windows: Vec<Arc<Entry>>,
    pub shapes: Vec<f64>,
    pub lists: HashMap<String, list::Model>,
}

impl OfServer {
    /// A list turned off keeps its pictures and refuses none.
    pub fn uses(&self, entry: &Entry) -> bool {
        entry.list_id.as_ref().is_none_or(|id| {
            let list = self.lists.get(id);
            list.is_some_and(|list| list.enabled)
        })
    }
}

/// What was read, and when.
type Read<T> = (T, Instant);

#[derive(Default)]
struct Known {
    everywhere: Option<Read<Entries>>,
    /// By server whose data is used.
    servers: HashMap<String, Read<Arc<OfServer>>>,
}

static KNOWN: LazyLock<Mutex<Known>> = LazyLock::new(Mutex::default);

fn known() -> MutexGuard<'static, Known> {
    KNOWN.lock_anyway()
}

fn is_fresh<T>((_, since): &Read<T>) -> bool {
    since.elapsed() < FRESH_FOR
}

/// Its pictures or its lists changed: they are read again for the next message.
pub async fn forget(db: &ADb, guild_id: &str) {
    let data_id = data_server(db, guild_id).await;
    known().servers.remove(&data_id);
}

/// What every server refuses.
pub(in crate::content::vision) async fn everywhere(db: &ADb) -> Result<Entries, DbErr> {
    if let Some((entries, _)) = known().everywhere.as_ref().filter(|read| is_fresh(read)) {
        return Ok(Arc::clone(entries));
    }
    seed::plant_once(db).await;
    let rows = search!(image::Entity =>
        GuildId isnull, Status eq BLOCKED, Fingerprint not_null, desc Hits, desc CreatedAt)
    .limit(MOST_EVERYWHERE)
    .into_select();
    let entries = Arc::new(read(db, rows).await?);
    known().everywhere = Some((Arc::clone(&entries), Instant::now()));
    Ok(entries)
}

/// What the server whose data is `data_id` refuses or allows.
pub(in crate::content::vision) async fn of_server(
    db: &ADb,
    data_id: &str,
) -> Result<Arc<OfServer>, DbErr> {
    if let Some((server, _)) = known().servers.get(data_id).filter(|read| is_fresh(read)) {
        return Ok(Arc::clone(server));
    }
    let rows = search!(image::Entity =>
        GuildId eq data_id, Fingerprint not_null, desc Hits, desc CreatedAt)
    .limit(MOST_OF_A_SERVER)
    .into_select();
    let (entries, lists) = tokio::try_join!(
        read(db, rows),
        search!(list::Entity => GuildId eq data_id).all(db),
    )?;
    let lists = lists.into_iter().map(|list| (list.id.clone(), list));
    let mut server = OfServer {
        lists: lists.collect(),
        ..OfServer::default()
    };
    let mut entries = entries;
    entries.retain(|entry| server.uses(entry));
    server.entries = Arc::new(entries);

    // What the staff chose to look for comes first.
    let refused = server.entries.iter().filter(|entry| !entry.is_allowed);
    let mut refused: Vec<_> = refused
        .filter(|entry| entry.fingerprint.is_some())
        .cloned()
        .collect();
    refused.sort_by_key(|entry| entry.list_id.is_none());
    refused.truncate(MOST_IN_WINDOWS);
    let prints = refused
        .iter()
        .filter_map(|entry| entry.fingerprint.as_ref());
    server.shapes = windows::shapes_of(prints.map(|print| print.raw_aspect), MOST_SHAPES);
    server.in_windows = refused;

    let server = Arc::new(server);
    let mut known = known();
    known.servers.retain(|_, read| is_fresh(read));
    let read = (Arc::clone(&server), Instant::now());
    known.servers.insert(data_id.to_string(), read);
    Ok(server)
}

/// Thousands of fingerprints are read away from the messages, which they would hold.
async fn read(db: &ADb, rows: Select<image::Entity>) -> Result<Vec<Arc<Entry>>, DbErr> {
    let rows = rows.into_partial_model::<Row>().all(db).await?;
    let reading = spawn_blocking(move || {
        let entries = rows.into_iter().map(Entry::from);
        entries.map(Arc::new).collect::<Vec<_>>()
    });
    let read = reading.await;
    read.map_err(|error| DbErr::Custom(format!("catalogue d'images illisible : {error}")))
}

//! What changed while the bot wasn't there: Discord tells all the channels of a server when
//! the bot connects.
use runique::prelude::*;
use sea_query::OnConflict;
use twilight_model::{
    channel::Channel,
    gateway::{event::Event, payload::incoming::GuildCreate},
};

use super::mark_all_gone;
use base_database::db::now;
use base_discord::server_content::server::{self, kind};
use discord_shared::{failures::Failed, module::Heard};
use entities_measures::guild_channel_record::{ActiveModel, Column, Entity};
use entities_servers::guild;
use entities_support::guild_network_member as joined;
use guild_core::network::data_server;

/// The most lines in one query.
const LINES: usize = 500;
/// The TypeScript bot writes a server down shortly after it joins it.
const NEXT_TRY: Duration = Duration::from_secs(30);
const TRIES: usize = 6;

/// A channel as Discord tells it, then as it is written down.
struct Seen {
    id: String,
    name: String,
    kind: i32,
    parent_id: Option<String>,
    parent_name: Option<String>,
}

struct Server {
    guild_id: String,
    channels: Vec<Seen>,
    /// What was written since is more recent.
    seen_at: NaiveDateTime,
}

/// Even where the module is off, as the TypeScript bot does when it starts: nothing tells
/// what was missed once it is on again.
pub async fn on_server_found(heard: &Heard) -> Result<(), Failed> {
    let (Some(guild_id), Event::GuildCreate(found)) = (&heard.guild_id, &heard.event) else {
        return Ok(());
    };
    let GuildCreate::Available(found) = &**found else {
        return Ok(());
    };
    let server = Server {
        guild_id: guild_id.clone(),
        channels: described(&found.channels, &found.threads),
        seen_at: now(),
    };
    let db = &heard.engine.db;
    if is_written_down(db, guild_id).await? {
        align(db, server).await?;
        return Ok(());
    }
    let db = db.clone();
    tokio::spawn(async move {
        if let Err(error) = align_later(&db, server).await {
            tracing::warn!(%error, "salons d'un nouveau serveur non enregistrés");
        }
    });
    Ok(())
}

fn described(channels: &[Channel], threads: &[Channel]) -> Vec<Seen> {
    let all = || channels.iter().chain(threads);
    let names: HashMap<_, &str> = all()
        .filter_map(|channel| Some((channel.id, channel.name.as_deref()?)))
        .collect();
    all()
        .filter_map(|channel| {
            let parent = channel.parent_id;
            Some(Seen {
                id: channel.id.to_string(),
                name: channel.name.clone()?,
                kind: i32::from(u8::from(channel.kind)),
                parent_id: parent.map(|id| id.to_string()),
                parent_name: parent
                    .and_then(|id| names.get(&id))
                    .map(ToString::to_string),
            })
        })
        .collect()
}

/// No channel can be written for a server the database doesn't know.
async fn is_written_down(db: &ADb, guild_id: &str) -> Result<bool, DbErr> {
    let found = search!(guild::Entity => Id eq guild_id).count(db).await?;
    Ok(found > 0)
}

async fn align_later(db: &ADb, server: Server) -> Result<(), DbErr> {
    for _ in 0..TRIES {
        tokio::time::sleep(NEXT_TRY).await;
        if is_written_down(db, &server.guild_id).await? {
            return align(db, server).await;
        }
    }
    Ok(())
}

async fn align(db: &ADb, server: Server) -> Result<(), DbErr> {
    let data_id = data_server(db, &server.guild_id).await;
    let data_id = data_id.as_str();
    let written = search!(Entity => GuildId eq data_id).all(db).await?;
    let written: HashMap<&str, _> = written
        .iter()
        .map(|record| (record.channel_id.as_str(), record))
        .collect();

    let changed = server.channels.iter().filter(|seen| {
        written.get(seen.id.as_str()).is_none_or(|record| {
            let is_same = record.name == seen.name
                && record.kind == seen.kind
                && record.parent_id == seen.parent_id
                && record.parent_name == seen.parent_name
                && record.deleted_at.is_none();
            !is_same && record.updated_at < server.seen_at
        })
    });
    let rows: Vec<ActiveModel> = changed.map(|seen| row(data_id, seen)).collect();
    for rows in rows.chunks(LINES) {
        Entity::insert_many(rows.to_vec())
            .on_conflict(
                OnConflict::columns([Column::GuildId, Column::ChannelId])
                    .update_columns([
                        Column::Name,
                        Column::Kind,
                        Column::ParentId,
                        Column::ParentName,
                        Column::DeletedAt,
                        Column::UpdatedAt,
                    ])
                    .to_owned(),
            )
            .exec_without_returning(db)
            .await?;
    }

    let there: HashSet<&str> = server
        .channels
        .iter()
        .map(|seen| seen.id.as_str())
        .collect();
    let mut gone: Vec<(&str, Option<&str>)> = written
        .values()
        .filter(|record| record.deleted_at.is_none() && record.updated_at < server.seen_at)
        // Discord doesn't tell the archived threads: only the end of their channel does.
        .map(|record| {
            let channel_id = record.parent_id.as_deref();
            let channel_id = channel_id.filter(|_| is_thread(record.kind));
            (record.channel_id.as_str(), channel_id)
        })
        .collect();
    leave_out(&mut gone, |id| there.contains(id));
    if gone.is_empty() {
        return Ok(());
    }
    // Those of the other servers of the network are written down with these.
    for guild_id in others_of_network(db, &server.guild_id).await? {
        let Ok(other) = server::server(&guild_id).await else {
            // Nobody can tell whose they are: another time.
            return Ok(());
        };
        if let Some(other) = &*other {
            leave_out(&mut gone, |id| other.channel(id).is_some());
        }
    }
    let gone: Vec<String> = gone.into_iter().map(|(id, _)| id.to_string()).collect();
    if gone.is_empty() {
        return Ok(());
    }
    mark_all_gone(db, data_id, gone).await
}

/// Takes off the channels that are there, and the threads whose channel is.
fn leave_out(gone: &mut Vec<(&str, Option<&str>)>, is_there: impl Fn(&str) -> bool) {
    gone.retain(|(id, channel_id)| !is_there(id) && !channel_id.is_some_and(&is_there));
}

fn is_thread(kind: i32) -> bool {
    let kind = u8::try_from(kind).ok();
    kind.is_some_and(|kind| {
        matches!(
            kind,
            kind::ANNOUNCEMENT_THREAD | kind::PUBLIC_THREAD | kind::PRIVATE_THREAD
        )
    })
}

fn row(data_id: &str, seen: &Seen) -> ActiveModel {
    ActiveModel {
        guild_id: Set(data_id.to_string()),
        channel_id: Set(seen.id.clone()),
        name: Set(seen.name.clone()),
        kind: Set(seen.kind),
        parent_id: Set(seen.parent_id.clone()),
        parent_name: Set(seen.parent_name.clone()),
        deleted_at: Set(None),
        created_at: Set(now()),
        updated_at: Set(now()),
        ..Default::default()
    }
}

/// None outside a network.
async fn others_of_network(db: &ADb, guild_id: &str) -> Result<Vec<String>, DbErr> {
    let own = search!(joined::Entity => GuildId eq guild_id)
        .first(db)
        .await?;
    let Some(own) = own else {
        return Ok(Vec::new());
    };
    let network_id = own.network_id.as_str();
    search!(joined::Entity => NetworkId eq network_id, GuildId ne guild_id)
        .into_select()
        .select_only()
        .column(joined::Column::GuildId)
        .into_tuple()
        .all(db)
        .await
}

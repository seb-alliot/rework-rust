//! Those in the table `temp_voice_channels`, whose rows are of the server itself even in a
//! network. The TypeScript bot reads and writes the same ones.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    sea_orm::ActiveValue::Unchanged,
};

use super::{TempChannel, memory};
use crate::{
    renaming::Renames,
    requests::AccessRequests,
    rights::Visibility,
    writing::{Origins, WriteMode},
};
use base_writing::format::is_discord_id;
use entities_servers::temp_voice_channel::{ActiveModel, Entity, Model};

fn now() -> i64 {
    Utc::now().timestamp_millis()
}

fn row(channel_id: &str) -> ActiveModel {
    ActiveModel {
        id: Unchanged(channel_id.to_string()),
        ..Default::default()
    }
}

/// Writes down a channel that was just opened.
pub async fn add(db: &ADb, channel_id: &str, channel: &TempChannel) -> Result<(), DbErr> {
    let row = ActiveModel {
        id: Set(channel_id.to_string()),
        guild_id: Set(channel.guild_id.clone()),
        creator_id: Set(channel.owner_id.clone()),
        generator_channel_id: Set(channel.generator_id.clone()),
        write_mode: Set(channel.write_mode.map(|mode| mode.name().to_string())),
        visibility: Set(channel.visibility.map(|seen| seen.name().to_string())),
        ..Default::default()
    };
    row.insert(db).await?;
    Ok(())
}

/// Writes down what the panel holds: the renames, the requests, and the visibility once
/// one was chosen. Nothing for a channel that is gone.
pub async fn save_panel_state(db: &ADb, channel_id: &str) -> Result<(), DbErr> {
    let Some(channel) = memory::read(channel_id) else {
        return Ok(());
    };
    let mut row = row(channel_id);
    row.rename_history = Set(Some(channel.renames.to_json()));
    row.access_requests = Set(Some(channel.requests.to_json(now())));
    if let Some(visibility) = channel.visibility {
        row.visibility = Set(Some(visibility.name().to_string()));
    }
    row.update(db).await?;
    Ok(())
}

pub async fn save_write_mode(
    db: &ADb,
    channel_id: &str,
    mode: Option<WriteMode>,
) -> Result<(), DbErr> {
    let mut row = row(channel_id);
    row.write_mode = Set(mode.map(|mode| mode.name().to_string()));
    row.update(db).await?;
    Ok(())
}

pub async fn save_write_exceptions(
    db: &ADb,
    channel_id: &str,
    exceptions: &HashMap<String, bool>,
) -> Result<(), DbErr> {
    let mut row = row(channel_id);
    row.write_exceptions = Set(Some(json!(exceptions)));
    row.update(db).await?;
    Ok(())
}

pub async fn save_owner(db: &ADb, channel_id: &str, owner_id: &str) -> Result<(), DbErr> {
    let mut row = row(channel_id);
    row.creator_id = Set(owner_id.to_string());
    row.update(db).await?;
    Ok(())
}

/// The role the channel is reserved for, `None` once it is for none.
pub async fn save_reserved_role(
    db: &ADb,
    channel_id: &str,
    role_id: Option<&str>,
) -> Result<(), DbErr> {
    let mut row = row(channel_id);
    row.role_id = Set(role_id.map(str::to_string));
    row.update(db).await?;
    Ok(())
}

/// Read each time: the dashboard changes it too.
pub async fn reserved_role(db: &ADb, channel_id: &str) -> Result<Option<String>, DbErr> {
    let row = search!(Entity => Id eq channel_id).first(db).await?;
    Ok(row.and_then(|row| row.role_id))
}

/// The server of a channel the bot no longer remembers; `None` for one that isn't temporary.
pub async fn server_of(db: &ADb, channel_id: &str) -> Result<Option<String>, DbErr> {
    let row = search!(Entity => Id eq channel_id).first(db).await?;
    Ok(row.map(|row| row.guild_id))
}

/// A row that is already gone is no error.
pub async fn remove(db: &ADb, channel_id: &str) -> Result<(), DbErr> {
    Entity::delete_by_id(channel_id).exec(db).await?;
    Ok(())
}

/// The channels these servers had when the bot stopped, by identifier, to keep in memory
/// once they are found on Discord.
pub async fn of_servers(
    db: &ADb,
    guild_ids: Vec<String>,
) -> Result<Vec<(String, TempChannel)>, DbErr> {
    let rows = search!(Entity => GuildId in (guild_ids)).all(db).await?;
    let now = now();
    Ok(rows.into_iter().map(|row| found_again(row, now)).collect())
}

fn found_again(row: Model, now: i64) -> (String, TempChannel) {
    let exceptions = row.write_exceptions.as_ref().and_then(Value::as_object);
    let exceptions = exceptions.into_iter().flatten();
    let exceptions = exceptions.filter(|(id, _)| is_discord_id(id));
    let channel = TempChannel {
        renames: Renames::read(row.rename_history.as_ref(), now),
        requests: AccessRequests::read(row.access_requests.as_ref(), now),
        write_exceptions: exceptions
            .filter_map(|(id, writes)| Some((id.clone(), writes.as_bool()?)))
            .collect(),
        write_mode: row.write_mode.as_deref().and_then(WriteMode::named),
        // One nobody knows is seen by all, whatever the generator says.
        visibility: row
            .visibility
            .filter(|name| !name.is_empty())
            .map(|name| Visibility::named(&name).unwrap_or_default()),
        guild_id: row.guild_id,
        owner_id: row.creator_id,
        generator_id: row.generator_channel_id,
        is_reserved_for_members: false,
        panel_id: None,
        owner_left_at: None,
        origins: Origins::default(),
    };
    (row.id, channel)
}

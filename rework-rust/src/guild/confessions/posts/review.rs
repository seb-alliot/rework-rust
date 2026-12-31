//! What the staff decides of a confession that waits.
use runique::prelude::*;

use super::{
    Place,
    channels::private_log,
    private_messages::tell,
    sending::{entry, publish},
    shown::{State, staff_line},
};
use crate::settings::Settings;
use base_database::data_server::data_server;
use base_discord::requests::messages::Message;
use base_discord_people::identities::server_name;
use base_writing::bot_texts::said_with;
use entities_community_life::confession::{ActiveModel, Column, ConfessionStatus, Entity, Model};

pub enum Decision {
    /// Done: what the log now says of the confession.
    Taken(Box<Message>),
    AlreadyTaken,
    /// Accepted, but it couldn't be posted: it still waits.
    NotPosted,
}

/// Publishes the confession or refuses it, and tells its author. `log_id` is the channel
/// of the line whose button was pressed: the author is only named there if it is still the
/// private log.
pub async fn review(
    place: Place<'_>,
    confession_id: &str,
    is_accepted: bool,
    staff_id: &str,
    log_id: Option<&str>,
) -> Result<Decision, DbErr> {
    let (db, guild_id) = (&place.engine.db, place.guild_id);
    let data_id = data_server(db, guild_id).await;
    let (status, state) = if is_accepted {
        (ConfessionStatus::Published, State::Published)
    } else {
        (ConfessionStatus::Rejected, State::Refused)
    };
    let taken = Entity::update_many()
        .set(ActiveModel {
            status: Set(status),
            ..Default::default()
        })
        .filter(Column::Id.eq(confession_id))
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::Status.eq(ConfessionStatus::Pending))
        .filter(Column::DeletedAt.is_null())
        .exec(db)
        .await?;
    if taken.rows_affected == 0 {
        return Ok(Decision::AlreadyTaken);
    }
    let confession = search!(Entity => Id eq confession_id).first(db).await?;
    let Some(confession) = confession else {
        return Ok(Decision::AlreadyTaken);
    };

    let settings = Settings::read_or_usual(db, guild_id).await?;
    let url = if is_accepted {
        let url = publish(place, &confession, &settings).await;
        if url.is_none() {
            put_back(db, confession_id).await?;
            return Ok(Decision::NotPosted);
        }
        url
    } else {
        None
    };

    let line = if is_accepted {
        "conf_log_approved"
    } else {
        "conf_log_refused"
    };
    let number = confession.number.to_string();
    let staff = format!("<@{staff_id}>");
    let line = said_with(place.lang, line, &[("number", &number), ("staff", &staff)]);
    staff_line(place, &settings, line, None).await;
    tell_author(place, &confession, is_accepted).await;

    let mut entry = entry(place, &settings, &confession, state, url);
    if entry.author_id.is_some() {
        let private = private_log(guild_id, &settings).await;
        if private.is_none_or(|private| Some(private.id.as_str()) != log_id) {
            entry.author_id = None;
        }
    }
    Ok(Decision::Taken(Box::new(entry.message(place.lang))))
}

async fn put_back(db: &ADb, confession_id: &str) -> Result<(), DbErr> {
    Entity::update_many()
        .set(ActiveModel {
            status: Set(ConfessionStatus::Pending),
            ..Default::default()
        })
        .filter(Column::Id.eq(confession_id))
        .exec(db)
        .await?;
    Ok(())
}

async fn tell_author(place: Place<'_>, confession: &Model, is_accepted: bool) {
    let name = if is_accepted {
        "conf_dm_approved"
    } else {
        "conf_dm_refused"
    };
    let number = confession.number.to_string();
    let server = server_name(place.guild_id).await;
    let told = said_with(
        place.lang,
        name,
        &[("number", &number), ("server", &server)],
    );
    tell(place, &confession.author_id, told, &server).await;
}

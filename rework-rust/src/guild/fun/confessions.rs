//! `GET /fun/confessions`: the latest anonymous confessions, without their
//! authors.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::enter;
use crate::{
    common::{format::iso_date, response::Failure},
    entities::confession::{Column, Entity},
    guild::{access::InGuild, network::data_server},
};

const MOST_CONFESSIONS: u64 = 50;

/// What the page shows of a confession: never who wrote it.
type Shown = (
    i32,
    String,
    NaiveDateTime,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
);

/// `GET /fun/confessions`, the latest first.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    enter(db, &member).await?;
    let data_id = data_server(db, &member.guild_id).await;

    let confessions: Vec<Shown> = Entity::find()
        .select_only()
        .columns([
            Column::Number,
            Column::Content,
            Column::CreatedAt,
            Column::RevealedAt,
            Column::DeletedAt,
        ])
        .filter(Column::GuildId.eq(data_id))
        .order_by_desc(Column::Number)
        .limit(MOST_CONFESSIONS)
        .into_tuple()
        .all(db)
        .await?;
    let confessions: Vec<Value> = confessions
        .iter()
        .map(|(number, content, created_at, revealed_at, deleted_at)| {
            json!({
                "number": number,
                "content": content,
                "createdAt": iso_date(created_at),
                "revealedAt": revealed_at.as_ref().map(iso_date),
                "deletedAt": deleted_at.as_ref().map(iso_date),
            })
        })
        .collect();
    Ok(Json(json!({ "confessions": confessions })).into_response())
}

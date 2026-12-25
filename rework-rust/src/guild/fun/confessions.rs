//! `GET /fun/confessions`: the latest anonymous confessions, without their
//! authors.
use runique::prelude::Serialize;
use runique::prelude::*;

use super::enter;
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_community_life::confession::{Column, Entity};
use guild_core::{access::InGuild, network::data_server};

const MOST_CONFESSIONS: u64 = 50;

/// What the page shows of a confession: never who wrote it.
type Shown = (
    i32,
    String,
    NaiveDateTime,
    Option<NaiveDateTime>,
    Option<NaiveDateTime>,
);

#[derive(Serialize)]
pub struct ConfessionsAnswer<'a> {
    pub confessions: Vec<ListedConfession<'a>>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedConfession<'a> {
    pub number: i32,
    pub content: &'a str,
    pub created_at: String,
    pub revealed_at: Option<String>,
    pub deleted_at: Option<String>,
}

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
    let confessions: Vec<_> = confessions
        .iter()
        .map(
            |(number, content, created_at, revealed_at, deleted_at)| ListedConfession {
                number: *number,
                content,
                created_at: iso_date(created_at),
                revealed_at: revealed_at.as_ref().map(iso_date),
                deleted_at: deleted_at.as_ref().map(iso_date),
            },
        )
        .collect();
    Ok(Json(ConfessionsAnswer { confessions }).into_response())
}

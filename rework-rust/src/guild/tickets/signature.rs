//! `/tickets/signature`: what the member who reads it signs their answers
//! with, and whether the bot posts them under their name.
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use super::enter;
use crate::{
    common::{
        db::create_or_change,
        request::JsonBody,
        response::Failure,
        sent_values::{cut, text},
    },
    entities::ticket_staff_signature::{ActiveModel, Column, Entity},
    guild::access::InGuild,
};

const LONGEST_SIGNATURE: usize = 1000;

fn shown(content: &str, is_sent_as_me: bool) -> Response {
    Json(json!({ "content": content, "sendAsMe": is_sent_as_me })).into_response()
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;

    let signature = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(member.session.user_id.as_str()))
        .one(db)
        .await?;

    Ok(signature.map_or_else(
        || shown("", true),
        |signature| shown(&signature.content, signature.send_as_me),
    ))
}

pub async fn write(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;

    let content = cut(text(body.get("content")), LONGEST_SIGNATURE);
    let row = ActiveModel {
        guild_id: Set(data_id),
        user_id: Set(member.session.user_id.clone()),
        content: Set(content.to_string()),
        send_as_me: Set(body.get("sendAsMe").and_then(Value::as_bool) == Some(true)),
        ..Default::default()
    };
    let saved = create_or_change(db, row, &[Column::GuildId, Column::UserId]).await?;

    Ok(shown(&saved.content, saved.send_as_me))
}

//! `/tickets/signature`: what the member who reads it signs their answers
//! with, and whether the bot posts them under their name.
use runique::prelude::serde_json::{Value, json};
use runique::{http::request::Request as Page, prelude::*};

use crate::{enter, formulaires::Signature};
use base_database::db::create_or_change;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_support::ticket_staff_signature::{ActiveModel, Column, Entity};
use form_shared::sent_columns::checked;
use guild_core::access::InGuild;

fn signature_answer(content: &str, is_sent_as_me: bool) -> Response {
    Json(json!({ "content": content, "sendAsMe": is_sent_as_me })).into_response()
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;

    let signature: Option<(String, bool)> = Entity::find()
        .select_only()
        .columns([Column::Content, Column::SendAsMe])
        .filter(Column::GuildId.eq(data_id))
        .filter(Column::UserId.eq(member.session.user_id.as_str()))
        .into_tuple()
        .one(db)
        .await?;

    Ok(signature.map_or_else(
        || signature_answer("", true),
        |(content, is_sent_as_me)| signature_answer(&content, is_sent_as_me),
    ))
}

pub async fn save_signature(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, &member).await?;
    let content = Signature::kept(text(body.get("content")));
    let is_sent_as_me = body.get("sendAsMe").and_then(Value::as_bool) == Some(true);
    save(&engine, &member, data_id, content, is_sent_as_me).await
}

/// The same from the form of the page.
pub async fn write_sent(
    engine: &AEngine,
    member: &InGuild,
    sent: Signature,
    request: &Page,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, member).await?;
    let form = checked(sent, request).await?;
    save(
        engine,
        member,
        data_id,
        form.content(),
        form.is_sent_as_me(),
    )
    .await
}

async fn save(
    engine: &AEngine,
    member: &InGuild,
    data_id: String,
    content: &str,
    is_sent_as_me: bool,
) -> Result<Response, Failure> {
    let row = ActiveModel {
        guild_id: Set(data_id),
        user_id: Set(member.session.user_id.clone()),
        content: Set(content.to_string()),
        send_as_me: Set(is_sent_as_me),
        ..Default::default()
    };
    let saved = create_or_change(&engine.db, row, &[Column::GuildId, Column::UserId]).await?;

    Ok(signature_answer(&saved.content, saved.send_as_me))
}

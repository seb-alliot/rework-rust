//! `/tickets/signature`: what the member who reads it signs their answers
//! with, and whether the bot posts them under their name.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, json},
        *,
    },
};

use crate::{enter, formulaires::Signature};
use base_database::db::create_or_change;
use base_web::{request::JsonBody, response::Failure};
use base_writing::sent_values::text;
use entities_support::ticket_staff_signature::{ActiveModel, Column, Entity, Model};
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

    let (content, is_sent_as_me) = of_member(db, &data_id, &member.session.user_id).await?;
    Ok(signature_answer(&content, is_sent_as_me))
}

/// What the member signs with, empty without a signature, and whether the bot posts their
/// answers under their name. `data_id` is the server whose rows are used, the `guild_id` of
/// a ticket.
// Bot: ticketMacroService.ts, `getStaffSignature`.
pub async fn of_member(db: &ADb, data_id: &str, user_id: &str) -> Result<(String, bool), DbErr> {
    let own: Option<(String, bool)> = search!(Entity => GuildId eq data_id, UserId eq user_id)
        .into_select()
        .select_only()
        .columns([Column::Content, Column::SendAsMe])
        .into_tuple()
        .one(db)
        .await?;
    Ok(own.unwrap_or_else(|| (String::new(), true)))
}

/// Keeps what the member signs with, not how their answers are sent. An empty one stays: it
/// also says that.
pub async fn sign_with(db: &ADb, data_id: &str, user_id: &str, content: &str) -> Result<(), DbErr> {
    let signed = ActiveModel {
        content: Set(content.to_string()),
        ..of(data_id, user_id)
    };
    write(db, signed).await.map(drop)
}

/// Keeps under which name the answers of the member are sent, not their signature.
pub async fn send_as_me(
    db: &ADb,
    data_id: &str,
    user_id: &str,
    is_sent_as_me: bool,
) -> Result<(), DbErr> {
    let chosen = ActiveModel {
        send_as_me: Set(is_sent_as_me),
        ..of(data_id, user_id)
    };
    write(db, chosen).await.map(drop)
}

fn of(data_id: &str, user_id: &str) -> ActiveModel {
    ActiveModel {
        guild_id: Set(data_id.to_string()),
        user_id: Set(user_id.to_string()),
        ..<ActiveModel as Default>::default()
    }
}

async fn write(db: &ADb, row: ActiveModel) -> Result<Model, DbErr> {
    create_or_change(db, row, &[Column::GuildId, Column::UserId]).await
}

pub async fn save_signature(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let data_id = enter(&engine.db, &member).await?;
    let content = Signature::kept(text(body.get("content")));
    let is_sent_as_me = body.get("sendAsMe").and_then(Value::as_bool) == Some(true);
    save(&engine, &member, &data_id, content, is_sent_as_me).await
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
        &data_id,
        form.content(),
        form.is_sent_as_me(),
    )
    .await
}

async fn save(
    engine: &AEngine,
    member: &InGuild,
    data_id: &str,
    content: &str,
    is_sent_as_me: bool,
) -> Result<Response, Failure> {
    let row = ActiveModel {
        content: Set(content.to_string()),
        send_as_me: Set(is_sent_as_me),
        ..of(data_id, &member.session.user_id)
    };
    let saved = write(&engine.db, row).await?;

    Ok(signature_answer(&saved.content, saved.send_as_me))
}

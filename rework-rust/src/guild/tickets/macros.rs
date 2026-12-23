//! `/tickets/macros`: the answers the staff sends in one click, and what
//! each does to the ticket besides.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::t};

use super::enter;
use crate::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        db::now,
        format::{iso_date, strings_in},
        request::JsonBody,
        response::Failure,
        sent_values::{cut, number, text},
    },
    entities::ticket_macro::{ActiveModel, Column, Entity, Model},
    guild::access::InGuild,
};

const LONGEST_NAME: usize = 100;
/// What a Discord message holds: longer, sending would fail when the staff
/// clicks, not when the macro is saved.
const LONGEST_CONTENT: usize = 2000;
const LONGEST_CATEGORY: usize = 60;
/// A custom emoji, `<a:name:id>`, is longer than it looks.
const LONGEST_EMOJI: usize = 64;
const LONGEST_KEYWORD: usize = 60;
const LONGEST_TICKET_TYPE: usize = 100;
const LONGEST_ROLE: usize = 40;
const MOST_IN_A_LIST: usize = 50;

#[derive(Deserialize)]
pub struct MacroInPath {
    macro_id: String,
}

fn refused(status: StatusCode, why: &'static str) -> Failure {
    Failure::refused(status, &t(why))
}

/// A text within `longest`, `None` when empty.
fn short(sent: &Value, name: &str, longest: usize) -> Option<String> {
    Some(cut(text(sent.get(name)), longest))
        .filter(|text| !text.is_empty())
        .map(str::to_string)
}

/// The non-blank texts of a list, as sent.
fn ids(sent: &Value, name: &str) -> Vec<String> {
    let Some(list) = sent.get(name) else {
        return Vec::new();
    };
    strings_in(list)
        .filter(|id| !id.trim().is_empty())
        .take(MOST_IN_A_LIST)
        .map(str::to_string)
        .collect()
}

fn keywords(sent: &Value) -> Vec<String> {
    let Some(list) = sent.get("keywords") else {
        return Vec::new();
    };
    strings_in(list)
        .map(|keyword| cut(keyword.trim(), LONGEST_KEYWORD))
        .filter(|keyword| !keyword.is_empty())
        .take(MOST_IN_A_LIST)
        .map(str::to_string)
        .collect()
}

/// Every field of a macro, read one by one: a name and a content are the
/// only ones it can't do without. What isn't sent takes its usual value,
/// on a change as on a creation.
fn written(sent: &Value) -> Result<ActiveModel, Failure> {
    let name = short(sent, "name", LONGEST_NAME)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.ticket_macro_needs_name"))?;
    let content = short(sent, "content", LONGEST_CONTENT)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.ticket_macro_needs_content"))?;
    let position = number(sent.get("position")).map_or(0.0, |position| position.floor().max(0.0));
    let is_true = |name: &str| sent.get(name).and_then(Value::as_bool) == Some(true);

    Ok(ActiveModel {
        name: Set(name),
        category: Set(short(sent, "category", LONGEST_CATEGORY)),
        emoji: Set(short(sent, "emoji", LONGEST_EMOJI)),
        content: Set(content),
        enabled: Set(sent.get("enabled").and_then(Value::as_bool) != Some(false)),
        position: Set(position.min(f64::from(i32::MAX)) as i32),
        ticket_type_ids: Set(Some(ids(sent, "ticketTypeIds"))),
        allowed_role_ids: Set(Some(ids(sent, "allowedRoleIds"))),
        keywords: Set(Some(keywords(sent))),
        auto_send_on_open: Set(is_true("autoSendOnOpen")),
        set_ticket_type_id: Set(short(sent, "setTicketTypeId", LONGEST_TICKET_TYPE)),
        add_role_id: Set(short(sent, "addRoleId", LONGEST_ROLE)),
        remove_role_id: Set(short(sent, "removeRoleId", LONGEST_ROLE)),
        request_satisfaction: Set(is_true("requestSatisfaction")),
        close_ticket: Set(is_true("closeTicket")),
        updated_at: Set(now()),
        ..Default::default()
    })
}

fn shown(saved: &Model) -> Value {
    json!({
        "id": saved.id,
        "guildId": saved.guild_id,
        "name": saved.name,
        "category": saved.category,
        "emoji": saved.emoji,
        "content": saved.content,
        "enabled": saved.enabled,
        "position": saved.position,
        "ticketTypeIds": saved.ticket_type_ids.as_deref().unwrap_or_default(),
        "allowedRoleIds": saved.allowed_role_ids.as_deref().unwrap_or_default(),
        "keywords": saved.keywords.as_deref().unwrap_or_default(),
        "autoSendOnOpen": saved.auto_send_on_open,
        "setTicketTypeId": saved.set_ticket_type_id,
        "addRoleId": saved.add_role_id,
        "removeRoleId": saved.remove_role_id,
        "requestSatisfaction": saved.request_satisfaction,
        "closeTicket": saved.close_ticket,
        "usageCount": saved.usage_count,
        "lastUsedAt": saved.last_used_at.as_ref().map(iso_date),
        "createdAt": iso_date(&saved.created_at),
        "updatedAt": iso_date(&saved.updated_at),
    })
}

/// `GET /tickets/macros`, in the order the server gave them, then by name.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;

    let macros = Entity::find()
        .filter(Column::GuildId.eq(data_id))
        .order_by_asc(Column::Position)
        .order_by_asc(Column::Name)
        .all(db)
        .await?;
    let macros: Vec<Value> = macros.iter().map(shown).collect();
    Ok(Json(json!({ "macros": macros })).into_response())
}

/// `POST /tickets/macros`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let mut new = written(&sent)?;
    new.guild_id = Set(data_id);

    let saved = new.insert(db).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((StatusCode::CREATED, Json(json!({ "macro": shown(&saved) }))).into_response())
}

/// `PATCH /tickets/macros/{macro_id}`. The macro of another server isn't
/// changed by guessing its id.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MacroInPath { macro_id }): Path<MacroInPath>,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let changes = written(&sent)?;

    let own = || {
        Entity::find()
            .filter(Column::Id.eq(macro_id.as_str()))
            .filter(Column::GuildId.eq(data_id.as_str()))
    };
    let changed = Entity::update_many()
        .set(changes)
        .filter(Column::Id.eq(macro_id.as_str()))
        .filter(Column::GuildId.eq(data_id.as_str()))
        .exec(db)
        .await?;
    let saved = match own().one(db).await? {
        Some(saved) if changed.rows_affected > 0 => saved,
        _ => return Err(refused(StatusCode::NOT_FOUND, "api.ticket_macro_not_found")),
    };
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "macro": shown(&saved) })).into_response())
}

/// `DELETE /tickets/macros/{macro_id}`.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(MacroInPath { macro_id }): Path<MacroInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;

    let deleted = Entity::delete_many()
        .filter(Column::Id.eq(macro_id))
        .filter(Column::GuildId.eq(data_id))
        .exec(db)
        .await?;
    if deleted.rows_affected == 0 {
        return Err(refused(StatusCode::NOT_FOUND, "api.ticket_macro_not_found"));
    }
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}

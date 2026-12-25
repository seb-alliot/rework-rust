//! `/tickets/macros`: the answers the staff sends in one click, and what
//! each does to the ticket besides.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::{http::request::Request as Page, prelude::*, translation::t};

use crate::{enter, formulaires::MacroDetails};
use base::{
    cache::shared_with_bot::forget_server_at_once,
    common::{
        database::db::now,
        web::{
            request::JsonBody,
            response::Failure,
            sent_values::{number, text},
        },
        writing::format::{iso_date, strings_in},
    },
};
use entities_support::ticket_macro::{ActiveModel, Column, Entity, Model};
use form_shared::{save_in_row, sent_columns::checked, why_refused};
use guild_core::access::InGuild;

#[derive(Deserialize)]
pub struct MacroInPath {
    macro_id: String,
}

fn refused(status: StatusCode, why: &'static str) -> Failure {
    Failure::refused(status, &t(why))
}

/// The text sent as `name` for `column`, `None` when empty.
fn short(sent: &Value, name: &str, column: &str) -> Option<String> {
    MacroDetails::kept(column, text(sent.get(name)))
}

/// The non-blank texts of a list, as sent.
fn ids(sent: &Value, name: &str) -> Vec<String> {
    let Some(list) = sent.get(name) else {
        return Vec::new();
    };
    MacroDetails::ids_among(strings_in(list))
}

fn keywords(sent: &Value) -> Vec<String> {
    let Some(list) = sent.get("keywords") else {
        return Vec::new();
    };
    MacroDetails::keywords_among(strings_in(list))
}

/// Every field of a macro, read one by one: a name and a content are the
/// only ones it can't do without. What isn't sent takes its usual value,
/// on a change as on a creation.
fn read_macro(sent: &Value) -> Result<ActiveModel, Failure> {
    let name = short(sent, "name", "name")
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, MacroDetails::NEEDS_NAME))?;
    let content = short(sent, "content", "content")
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, MacroDetails::NEEDS_CONTENT))?;
    let position = number(sent.get("position")).map_or(0.0, |position| position.floor().max(0.0));
    let is_true = |name: &str| sent.get(name).and_then(Value::as_bool) == Some(true);

    Ok(ActiveModel {
        name: Set(name),
        category: Set(short(sent, "category", "category")),
        emoji: Set(short(sent, "emoji", "emoji")),
        content: Set(content),
        enabled: Set(sent.get("enabled").and_then(Value::as_bool) != Some(false)),
        position: Set(position.min(f64::from(i32::MAX)) as i32),
        ticket_type_ids: Set(Some(ids(sent, "ticketTypeIds"))),
        allowed_role_ids: Set(Some(ids(sent, "allowedRoleIds"))),
        keywords: Set(Some(keywords(sent))),
        auto_send_on_open: Set(is_true("autoSendOnOpen")),
        set_ticket_type_id: Set(short(sent, "setTicketTypeId", "set_ticket_type_id")),
        add_role_id: Set(short(sent, "addRoleId", "add_role_id")),
        remove_role_id: Set(short(sent, "removeRoleId", "remove_role_id")),
        request_satisfaction: Set(is_true("requestSatisfaction")),
        close_ticket: Set(is_true("closeTicket")),
        updated_at: Set(now()),
        ..Default::default()
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownMacro<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub name: &'a str,
    pub category: Option<&'a str>,
    pub emoji: Option<&'a str>,
    pub content: &'a str,
    pub enabled: bool,
    pub position: i32,
    pub ticket_type_ids: &'a [String],
    pub allowed_role_ids: &'a [String],
    pub keywords: &'a [String],
    pub auto_send_on_open: bool,
    pub set_ticket_type_id: Option<&'a str>,
    pub add_role_id: Option<&'a str>,
    pub remove_role_id: Option<&'a str>,
    pub request_satisfaction: bool,
    pub close_ticket: bool,
    pub usage_count: i32,
    pub last_used_at: Option<String>,
    pub created_at: String,
    pub updated_at: String,
}

fn macro_as_json(saved: &Model) -> ShownMacro<'_> {
    ShownMacro {
        id: &saved.id,
        guild_id: &saved.guild_id,
        name: &saved.name,
        category: saved.category.as_deref(),
        emoji: saved.emoji.as_deref(),
        content: &saved.content,
        enabled: saved.enabled,
        position: saved.position,
        ticket_type_ids: saved.ticket_type_ids.as_deref().unwrap_or_default(),
        allowed_role_ids: saved.allowed_role_ids.as_deref().unwrap_or_default(),
        keywords: saved.keywords.as_deref().unwrap_or_default(),
        auto_send_on_open: saved.auto_send_on_open,
        set_ticket_type_id: saved.set_ticket_type_id.as_deref(),
        add_role_id: saved.add_role_id.as_deref(),
        remove_role_id: saved.remove_role_id.as_deref(),
        request_satisfaction: saved.request_satisfaction,
        close_ticket: saved.close_ticket,
        usage_count: saved.usage_count,
        last_used_at: saved.last_used_at.as_ref().map(iso_date),
        created_at: iso_date(&saved.created_at),
        updated_at: iso_date(&saved.updated_at),
    }
}

#[derive(Serialize)]
pub struct MacrosAnswer<'a> {
    pub macros: Vec<ShownMacro<'a>>,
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
    let macros: Vec<_> = macros.iter().map(macro_as_json).collect();
    Ok(Json(MacrosAnswer { macros }).into_response())
}

/// Saves the macro `sent` from the page: the macro `macro_id`, or a new one without it.
pub async fn save_sent(
    engine: &AEngine,
    member: &InGuild,
    macro_id: Option<&str>,
    mut sent: MacroDetails,
    request: &Page,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, member).await?;
    match macro_id {
        Some(id) => save_in_row(sent.forms_mut(), MacroDetails::NAME, "id", id),
        None => {
            // The address calls it `new`, which is no row.
            sent.forms_mut().set_path_params(&StrMap::new());
            // Not a field: the member can't send it.
            sent.add_value("guild_id", &data_id);
        }
    }
    let form = checked(sent, request).await?;
    if let Some(id) = macro_id {
        let known = Entity::find_by_id(id)
            .filter(Column::GuildId.eq(data_id))
            .count(db)
            .await?;
        if known == 0 {
            return Err(refused(StatusCode::NOT_FOUND, "api.ticket_macro_not_found"));
        }
    }
    if let Err(form) = Box::pin(form.save(db)).await {
        return Err(why_refused(form.forms()));
    }
    forget_server_at_once(engine, &member.guild_id).await;
    Ok(Json(json!({ "success": true })).into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct MacroAnswer<'a> {
    #[serde(rename = "macro")]
    pub saved_macro: ShownMacro<'a>,
}

/// `POST /tickets/macros`.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    JsonBody(sent): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let data_id = enter(db, &member).await?;
    let mut new = read_macro(&sent)?;
    new.guild_id = Set(data_id);

    let saved = new.insert(db).await?;
    forget_server_at_once(&engine, &member.guild_id).await;
    Ok((
        StatusCode::CREATED,
        Json(MacroAnswer {
            saved_macro: macro_as_json(&saved),
        }),
    )
        .into_response())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ChangeMacroAnswer<'a> {
    #[serde(rename = "macro")]
    pub saved_macro: ShownMacro<'a>,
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
    let changes = read_macro(&sent)?;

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
    Ok(Json(ChangeMacroAnswer {
        saved_macro: macro_as_json(&saved),
    })
    .into_response())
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

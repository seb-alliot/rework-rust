//! Changing a list, and removing it.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
};
use sea_orm::ActiveValue::Unchanged;

use super::{
    LONGEST_DESCRIPTION, ListInPath, answer_ok,
    new_list::{LONGEST_KEY, free_key},
    note, refused,
    rights::{Board, Doing},
    sent, shown,
};
use crate::sent::{LONGEST_NAME, non_empty_text};
use base::{
    bot::told::live_updates,
    common::{
        database::db::now,
        web::{request::JsonBody, response::Failure},
    },
};
use entities_team::doing_list as list;
use guild_core::access::Own;

/// `PATCH /doing-lists/{list_id}`: changes the fields sent.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ListInPath { list_id }): Path<ListInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &list_id, Doing::Writing).await?;
    let mut changes = list::ActiveModel {
        id: Unchanged(board.list.id.clone()),
        updated_at: Set(now()),
        ..Default::default()
    };
    let mut fields = Vec::new();
    // A new key renames every reference (BOUT-12 becomes SHOP-12): the links
    // hold by identifier, none breaks.
    if body.get("key").is_some() {
        let wanted = non_empty_text(body.get("key"), LONGEST_KEY).unwrap_or_default();
        let wanted = wanted.to_uppercase();
        let key = free_key(db, &board.data_id, &wanted, Some(&board.list.id))
            .await?
            .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_key_invalid"))?;
        if key != wanted {
            let why = tf("api.list_key_taken", &[wanted]);
            return Err(Failure::refused(StatusCode::CONFLICT, &why));
        }
        changes.key = Set(key);
        fields.push("key");
    }
    if body.get("name").is_some() {
        changes.name = Set(name_in(&body)?);
        fields.push("name");
    }
    if body.get("description").is_some() {
        changes.description = Set(non_empty_text(body.get("description"), LONGEST_DESCRIPTION));
        fields.push("description");
    }
    // A module unlinked keeps its elements already pinned: what is followed
    // isn't lost, no more is added.
    if body.get("modules").is_some() {
        changes.modules = Set(Some(sent::modules(body.get("modules"))));
        fields.push("modules");
    }
    let list = changes.update(db).await?;
    let fields = if fields.is_empty() {
        "aucun changement".to_string()
    } else {
        fields.join(", ")
    };
    let details = format!("« {} » : {fields}.", list.name);
    note(db, &member, "Modification liste de suivi", &details).await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(Json(json!({ "list": shown::list(&list) })).into_response())
}

/// `DELETE /doing-lists/{list_id}`, with its steps and its cards.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ListInPath { list_id }): Path<ListInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &list_id, Doing::RemovingList).await?;
    list::Entity::delete_by_id(board.list.id.as_str())
        .exec(db)
        .await?;
    let details = format!("« {} ».", board.list.name);
    note(db, &member, "Suppression liste de suivi", &details).await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(answer_ok())
}

pub(super) fn name_in(body: &Value) -> Result<String, Failure> {
    non_empty_text(body.get("name"), LONGEST_NAME)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_name_missing"))
}

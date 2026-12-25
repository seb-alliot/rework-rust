//! What is said and kept about a card: its thread (comments, and what happened
//! to it) and its links to other cards of the server.
mod card_links;

use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};
use sea_orm::ActiveValue::Unchanged;

use super::{
    Board, Doing, answer_ok,
    cards::CardInPath,
    name_of, refused,
    sent::non_empty_text,
    shown::{self, COMMENT},
};
use base::{
    bot::told::live_updates,
    common::web::{request::JsonBody, response::Failure},
};
use entities_team::doing_list_event as event;
use guild_core::access::{InGuild, Own};

pub use card_links::{add_link, links_of, remove_link};

const MOST_LINES: u64 = 500;

const LONGEST_COMMENT: usize = 4000;

/// `GET /doing-lists/{list_id}/items/{item_id}/events`: the thread of a card,
/// oldest first.
pub async fn read_thread(
    Extension(engine): Extension<AEngine>,
    member: InGuild,
    Path(path): Path<CardInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &path.list_id, Doing::Reading).await?;
    let card = board.card(db, &path.item_id).await?;
    let lines = event::Entity::find()
        .filter(event::Column::ItemId.eq(card.id))
        .order_by_asc(event::Column::CreatedAt)
        .limit(MOST_LINES)
        .all(db)
        .await?;
    let lines: Vec<_> = lines.iter().map(shown::event).collect();
    Ok(Json(json!({ "events": lines })).into_response())
}

/// `POST /doing-lists/{list_id}/items/{item_id}/comments`
pub async fn add_comment(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<CardInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &path.list_id, Doing::Writing).await?;
    let card = board.card(db, &path.item_id).await?;
    let comment = event::ActiveModel {
        guild_id: Set(board.data_id.clone()),
        item_id: Set(card.id),
        actor_id: Set(member.session.user_id.clone()),
        actor_name: Set(name_of(&member)),
        kind: Set(COMMENT.to_string()),
        body: Set(Some(comment_in(&body)?)),
        ..Default::default()
    }
    .insert(db)
    .await?;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    let answer = json!({ "event": shown::event(&comment) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

#[derive(Deserialize)]
pub struct CommentInPath {
    list_id: String,
    item_id: String,
    event_id: String,
}

/// `PATCH /doing-lists/{list_id}/items/{item_id}/comments/{event_id}`: by who
/// wrote it only.
pub async fn change_comment(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<CommentInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &path.list_id, Doing::Writing).await?;
    let comment = comment_at(db, &board, &path).await?;
    if comment.actor_id != member.session.user_id {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.list_comment_author_edit",
        ));
    }
    let changed = event::ActiveModel {
        id: Unchanged(comment.id),
        body: Set(Some(comment_in(&body)?)),
        ..Default::default()
    }
    .update(db)
    .await?;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(Json(json!({ "event": shown::event(&changed) })).into_response())
}

/// `DELETE /doing-lists/{list_id}/items/{item_id}/comments/{event_id}`: by who
/// wrote it, or by who may delete in the section.
pub async fn remove_comment(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<CommentInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &path.list_id, Doing::Removing).await?;
    let comment = comment_at(db, &board, &path).await?;
    let wrote_it = comment.actor_id == member.session.user_id;
    if !wrote_it && !board.rights.may_remove_any_comment() {
        return Err(refused(
            StatusCode::FORBIDDEN,
            "api.list_comment_author_delete",
        ));
    }
    event::Entity::delete_by_id(comment.id).exec(db).await?;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(answer_ok())
}

/// The comment the path names, on its card.
async fn comment_at(
    db: &ADb,
    board: &Board,
    path: &CommentInPath,
) -> Result<event::Model, Failure> {
    let card = board.card(db, &path.item_id).await?;
    event::Entity::find_by_id(path.event_id.as_str())
        .filter(event::Column::ItemId.eq(card.id))
        .filter(event::Column::Kind.eq(COMMENT))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.list_comment_not_found"))
}

fn comment_in(body: &Value) -> Result<String, Failure> {
    non_empty_text(body.get("body"), LONGEST_COMMENT)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_comment_empty"))
}

//! What is said and kept about a card: its thread (comments, and what happened
//! to it) and its links to other cards of the server.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, Condition};

use super::{
    Board, Doing,
    cards::CardInPath,
    name_of, ok, refused,
    sent::{LINK_KINDS, one_of, written},
    shown::{self, COMMENT, Reference},
    tell_thread,
};
use crate::{
    common::{request::JsonBody, response::Failure},
    entities::{doing_list_event as event, doing_list_item as card, doing_list_item_link as link},
    guild::access::{InGuild, Own},
    routes::bot_rust::live_updates,
};

const MOST_LINES: u64 = 500;
const LONGEST_COMMENT: usize = 4000;
const MOST_LINKS: u64 = 50;
/// "Related to" has no direction: A to B and B to A are the same link.
const RELATES: &str = "RELATES";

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
    let lines: Vec<Value> = lines.iter().map(shown::event).collect();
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
    Ok(ok())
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
    written(body.get("body"), LONGEST_COMMENT)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_comment_empty"))
}

/// The links that touch one of `cards`, the other end being anywhere on the
/// server.
pub async fn links_of(db: &ADb, data_id: &str, cards: &[card::Model]) -> Result<Vec<Value>, DbErr> {
    if cards.is_empty() {
        return Ok(Vec::new());
    }
    let ids = || cards.iter().map(|card| card.id.as_str());
    let links = link::Entity::find()
        .filter(link::Column::GuildId.eq(data_id))
        .filter(
            Condition::any()
                .add(link::Column::FromId.is_in(ids()))
                .add(link::Column::ToId.is_in(ids())),
        )
        .all(db)
        .await?;
    let ends = ends_of(db, &links).await?;
    Ok(links
        .iter()
        .filter_map(|link| shown_link(link, &ends))
        .collect())
}

/// The cards at both ends of `links`.
async fn ends_of(db: &ADb, links: &[link::Model]) -> Result<Vec<Reference>, DbErr> {
    if links.is_empty() {
        return Ok(Vec::new());
    }
    let ids: HashSet<&str> = links
        .iter()
        .flat_map(|link| [link.from_id.as_str(), link.to_id.as_str()])
        .collect();
    let cards = card::Entity::find()
        .filter(card::Column::Id.is_in(ids))
        .all(db)
        .await?;
    shown::references(db, cards).await
}

/// Both ends of a link, among `ends`.
fn ends<'a>(link: &link::Model, among: &'a [Reference]) -> Option<(&'a Reference, &'a Reference)> {
    Some((end(among, &link.from_id)?, end(among, &link.to_id)?))
}

fn end<'a>(among: &'a [Reference], id: &str) -> Option<&'a Reference> {
    among.iter().find(|end| end.id == id)
}

fn shown_link(link: &link::Model, among: &[Reference]) -> Option<Value> {
    let (from, to) = ends(link, among)?;
    Some(json!({
        "id": link.id,
        "type": link.kind,
        "from": from.shown(),
        "to": to.shown(),
    }))
}

/// `POST /doing-lists/{list_id}/items/{item_id}/links`: links the card to
/// `targetId`. With `inward`, the card is the target ("is blocked by", "is
/// duplicated by").
pub async fn add_link(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<CardInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &path.list_id, Doing::Writing).await?;
    let card = board.card(db, &path.item_id).await?;
    let data_id = board.data_id.as_str();
    let kind = one_of(body.get("type"), &LINK_KINDS)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_link_kind_unknown"))?;
    let target = match body.get("targetId").and_then(Value::as_str) {
        Some(target_id) => {
            card::Entity::find_by_id(target_id)
                .select_only()
                .column(card::Column::Id)
                .filter(card::Column::GuildId.eq(data_id))
                .into_tuple::<String>()
                .one(db)
                .await?
        }
        None => None,
    };
    let target =
        target.ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.list_link_target_not_found"))?;
    if target == card.id {
        return Err(refused(StatusCode::BAD_REQUEST, "api.list_link_itself"));
    }
    let inward = body.get("inward").and_then(Value::as_bool) == Some(true);
    let (from_id, to_id) = if inward {
        (target.as_str(), card.id.as_str())
    } else {
        (card.id.as_str(), target.as_str())
    };

    let one_way = |from: &str, to: &str| {
        Condition::all()
            .add(link::Column::FromId.eq(from))
            .add(link::Column::ToId.eq(to))
    };
    let mut same = Condition::any().add(one_way(from_id, to_id));
    if kind == RELATES {
        same = same.add(one_way(to_id, from_id));
    }
    let exists = link::Entity::find()
        .filter(link::Column::Kind.eq(kind))
        .filter(same)
        .count(db)
        .await?
        > 0;
    if exists {
        return Err(refused(StatusCode::CONFLICT, "api.list_link_exists"));
    }
    let links = link::Entity::find()
        .filter(touching(&card.id))
        .count(db)
        .await?;
    if links >= MOST_LINKS {
        let why = tf("api.list_link_limit", &[MOST_LINKS]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }

    let link = link::ActiveModel {
        guild_id: Set(data_id.to_string()),
        from_id: Set(from_id.to_string()),
        to_id: Set(to_id.to_string()),
        kind: Set(kind.to_string()),
        created_by_id: Set(member.session.user_id.clone()),
        ..Default::default()
    }
    .insert(db)
    .await?;
    let among = ends_of(db, std::slice::from_ref(&link)).await?;
    tell_both(db, &member, &board, &link, &among, "linked").await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    let answer = json!({ "link": shown_link(&link, &among) });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

#[derive(Deserialize)]
pub struct LinkInPath {
    list_id: String,
    item_id: String,
    link_id: String,
}

/// `DELETE /doing-lists/{list_id}/items/{item_id}/links/{link_id}`
pub async fn remove_link(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<LinkInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &path.list_id, Doing::Removing).await?;
    let card = board.card(db, &path.item_id).await?;
    let link = link::Entity::find_by_id(path.link_id.as_str())
        .filter(touching(&card.id))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.list_link_not_found"))?;
    // Read before the link goes: the threads of both cards tell it.
    let among = ends_of(db, std::slice::from_ref(&link)).await?;
    link::Entity::delete_by_id(link.id.as_str())
        .exec(db)
        .await?;
    tell_both(db, &member, &board, &link, &among, "unlinked").await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(ok())
}

/// The links that start from the card or end at it.
fn touching(card_id: &str) -> Condition {
    Condition::any()
        .add(link::Column::FromId.eq(card_id))
        .add(link::Column::ToId.eq(card_id))
}

/// Tells the threads of both cards that they were linked, or no longer are.
async fn tell_both(
    db: &ADb,
    member: &InGuild,
    board: &Board,
    link: &link::Model,
    among: &[Reference],
    what: &str,
) {
    let Some((from, to)) = ends(link, among) else {
        return;
    };
    let told = json!({ "type": link.kind, "from": from.key, "to": to.key });
    tokio::join!(
        tell_thread(db, member, board, &from.id, what, Some(told.clone())),
        tell_thread(db, member, board, &to.id, what, Some(told)),
    );
}

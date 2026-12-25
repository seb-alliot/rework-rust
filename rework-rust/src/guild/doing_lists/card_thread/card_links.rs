//! The links of a card to the others.
use runique::prelude::Serialize;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
    utils::aliases::ADb,
};
use sea_orm::Condition;

use crate::{
    Board, Doing, answer_ok,
    cards::CardInPath,
    refused,
    sent::{LINK_KINDS, known_value},
    shown::{self, Reference},
    tell_thread,
};
use base::{
    bot::told::live_updates,
    common::web::{request::JsonBody, response::Failure},
};
use entities_team::{doing_list_item as card, doing_list_item_link as link};
use guild_core::access::{InGuild, Own};

const MOST_LINKS: u64 = 50;

/// "Related to" has no direction: A to B and B to A are the same link.
const RELATES: &str = "RELATES";

/// The links that touch one of `cards`, the other end being anywhere on the
/// server.
pub async fn links_of(
    db: &ADb,
    data_id: &str,
    cards: &[card::Model],
) -> Result<Vec<ShownLink>, DbErr> {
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
    Some((
        linked_end(among, &link.from_id)?,
        linked_end(among, &link.to_id)?,
    ))
}

fn linked_end<'a>(among: &'a [Reference], id: &str) -> Option<&'a Reference> {
    among.iter().find(|end| end.id == id)
}

#[derive(Serialize)]
pub struct ShownLink {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub from: Value,
    pub to: Value,
}

fn shown_link(link: &link::Model, among: &[Reference]) -> Option<ShownLink> {
    let (from, to) = ends(link, among)?;
    Some(ShownLink {
        id: link.id.clone(),
        kind: link.kind.clone(),
        from: from.shown(),
        to: to.shown(),
    })
}

#[derive(Serialize)]
pub struct AddedLink {
    pub link: Option<ShownLink>,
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
    let kind = known_value(body.get("type"), &LINK_KINDS)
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
    let answer = AddedLink {
        link: shown_link(&link, &among),
    };
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

#[derive(Deserialize)]
pub struct LinkInPath {
    pub(super) list_id: String,
    pub(super) item_id: String,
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
    Ok(answer_ok())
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

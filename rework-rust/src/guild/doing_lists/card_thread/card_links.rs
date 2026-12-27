//! The links of a card to the others.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
    utils::aliases::ADb,
};
use sea_orm::{Condition, TransactionTrait};

use crate::{
    Board, Doing, answer_of, answer_ok,
    cards::CardInPath,
    references::{Reference, references},
    refused,
    sent::{LINK_KINDS, known_value},
    steps::hold_list,
    tell_thread,
};
use base_bot::told::live_updates;
use base_web::{request::JsonBody, response::Failure};
use entities_team::{doing_list_item as card, doing_list_item_link as link};
use guild_core::access::{InGuild, Own};

const MOST_LINKS: u64 = 50;

/// "Related to" has no direction: A to B and B to A are the same link.
const RELATES: &str = "RELATES";

/// Some links, and the cards at both ends of each, by identifier.
pub struct Links {
    links: Vec<link::Model>,
    ends: HashMap<String, Reference>,
}

impl Links {
    /// The links that touch one of `cards`, the other end being anywhere on the
    /// server.
    pub async fn of(db: &ADb, data_id: &str, cards: &[card::Model]) -> Result<Self, DbErr> {
        if cards.is_empty() {
            return Self::with_ends(db, Vec::new()).await;
        }
        let ids = || cards.iter().map(|card| card.id.as_str());
        let links = search!(link::Entity => GuildId eq data_id)
            .filter(
                Condition::any()
                    .add(link::Column::FromId.is_in(ids()))
                    .add(link::Column::ToId.is_in(ids())),
            )
            .all(db)
            .await?;
        Self::with_ends(db, links).await
    }

    async fn with_ends(db: &ADb, links: Vec<link::Model>) -> Result<Self, DbErr> {
        let mut ends = HashMap::new();
        if !links.is_empty() {
            let ids: HashSet<&str> = links
                .iter()
                .flat_map(|link| [link.from_id.as_str(), link.to_id.as_str()])
                .collect();
            let cards = card::Entity::find()
                .filter(card::Column::Id.is_in(ids))
                .into_partial_model()
                .all(db)
                .await?;
            let cards = references(db, cards).await?;
            ends = cards.into_iter().map(|end| (end.id.clone(), end)).collect();
        }
        Ok(Self { links, ends })
    }

    /// Those whose two ends are known.
    pub fn shown(&self) -> impl Iterator<Item = ShownLink<'_>> {
        self.links.iter().filter_map(|link| {
            Some(ShownLink {
                id: &link.id,
                kind: &link.kind,
                from: self.ends.get(&link.from_id)?,
                to: self.ends.get(&link.to_id)?,
            })
        })
    }
}

#[derive(Serialize)]
pub struct ShownLink<'a> {
    pub id: &'a str,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub from: &'a Reference,
    pub to: &'a Reference,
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
    let card_id = board.card_id(db, &path.item_id).await?;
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
    if target == card_id {
        return Err(refused(StatusCode::BAD_REQUEST, "api.list_link_itself"));
    }
    let inward = body.get("inward").and_then(Value::as_bool) == Some(true);
    let (from_id, to_id) = if inward {
        (target.as_str(), card_id.as_str())
    } else {
        (card_id.as_str(), target.as_str())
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
    let transaction = db.begin().await?;
    // Nothing links the cards of the list meanwhile.
    hold_list(&transaction, &board.list.id).await?;
    let exists = search!(link::Entity => Kind eq kind)
        .filter(same)
        .into_select()
        .count(&transaction)
        .await?;
    if exists > 0 {
        return Err(refused(StatusCode::CONFLICT, "api.list_link_exists"));
    }
    let links = link::Entity::find()
        .filter(touching(&card_id))
        .count(&transaction)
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
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    let added = Links::with_ends(db, vec![link]).await?;
    let link = added.shown().next();
    tell_both(db, &member, &board, link.as_ref(), "linked").await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok((StatusCode::CREATED, answer_of("link", link)).into_response())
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
    let card_id = board.card_id(db, &path.item_id).await?;
    let link = link::Entity::find_by_id(path.link_id.as_str())
        .filter(touching(&card_id))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.list_link_not_found"))?;
    // Read before the link goes: the threads of both cards tell it.
    let link_id = link.id.clone();
    let removed = Links::with_ends(db, vec![link]).await?;
    link::Entity::delete_by_id(link_id).exec(db).await?;
    let link = removed.shown().next();
    tell_both(db, &member, &board, link.as_ref(), "unlinked").await;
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
    link: Option<&ShownLink<'_>>,
    what: &str,
) {
    let Some(ShownLink { kind, from, to, .. }) = link else {
        return;
    };
    let told = json!({ "type": kind, "from": from.key, "to": to.key });
    tokio::join!(
        tell_thread(db, member, board, &from.id, what, Some(told.clone())),
        tell_thread(db, member, board, &to.id, what, Some(told)),
    );
}

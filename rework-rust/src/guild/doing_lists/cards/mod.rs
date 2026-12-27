//! `/doing-lists/{list_id}/items`: the cards of a list. A card is free, or
//! pins an element of a linked module or a task of the planning.
mod card_changes;
mod new_card;
mod pinned_element;
mod sent_fields;

use runique::prelude::*;
use sea_orm::ActiveValue::Unchanged;

use super::{Board, Doing, answer_ok};
use base_bot::told::live_updates;
use base_database::places::numbered;
use base_web::response::Failure;
use entities_team::doing_list_item as card;
use guild_core::access::Own;

pub use card_changes::change;
pub use new_card::add;

pub(super) const LONGEST_DESCRIPTION: usize = 4000;

/// How far up a card's parents are followed to find a loop.
const DEEPEST: usize = 50;

#[derive(Deserialize)]
pub struct CardInPath {
    pub(super) list_id: String,
    pub(super) item_id: String,
}

/// Puts the card at `index` of the step, at its end without one, and numbers
/// the others again.
async fn place_card<C: ConnectionTrait>(
    db: &C,
    card_id: &str,
    step_id: &str,
    index: Option<i64>,
) -> Result<(), DbErr> {
    let others: Vec<(String, i32)> = card::Entity::find()
        .select_only()
        .columns([card::Column::Id, card::Column::Position])
        .filter(card::Column::ColumnId.eq(step_id))
        .filter(card::Column::Id.ne(card_id))
        .order_by_asc(card::Column::Position)
        .order_by_asc(card::Column::CreatedAt)
        .into_tuple()
        .all(db)
        .await?;
    let last = others.len();
    let index = index.map_or(last, |index| usize::try_from(index).unwrap_or(0).min(last));
    let moved: Vec<(&str, i32)> = others
        .iter()
        .enumerate()
        .filter_map(|(position, (id, current))| {
            // The cards from `index` on leave it its place.
            let position = (position + usize::from(position >= index)) as i32;
            (*current != position).then_some((id.as_str(), position))
        })
        .collect();
    numbered::<card::Entity>(
        card::Column::Id,
        card::Column::Position,
        Some(card::Column::UpdatedAt),
        &moved,
    )
    .exec(db)
    .await?;
    card::ActiveModel {
        id: Unchanged(card_id.to_string()),
        column_id: Set(step_id.to_string()),
        position: Set(index as i32),
        ..Default::default()
    }
    .update(db)
    .await?;
    Ok(())
}

/// `DELETE /doing-lists/{list_id}/items/{item_id}`: a card that was given to
/// someone leaves its task in their planning.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<CardInPath>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &path.list_id, Doing::Removing).await?;
    let card_id = board.card_id(db, &path.item_id).await?;
    card::Entity::delete_by_id(card_id).exec(db).await?;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(answer_ok())
}

//! Adding a card, free or pinned to an element.
use runique::sea_orm::TransactionTrait;
use runique::{
    aliases::ADb,
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
};

use super::pinned_element::{Pinned, pinned_in};
use crate::{
    Board, Doing, ListInPath, answer_of,
    finished_tasks::tell_finished,
    planning_tasks::{self, progress_in, steps_of},
    refused,
    sent::{CARD_KINDS, LONGEST_TITLE, TASKS, known_value, non_empty_text},
    shown::Around,
    steps::{check_room, end_of, hold_list},
    tell_thread,
};
use base_bot::told::live_updates;
use base_database::db::now;
use base_web::{request::JsonBody, response::Failure};
use entities_team::{doing_list as list, doing_list_item as card};
use guild_core::access::{InGuild, Own};

const MOST_CARDS: u64 = 500;

/// `POST /doing-lists/{list_id}/items`: a free card (`title`), or one that
/// pins an element (`sourceModule`, `sourceId`).
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ListInPath { list_id }): Path<ListInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &list_id, Doing::Writing).await?;
    let (card, pinned) = add_sent(db, &member, &board, &body).await?;
    let source = pinned.map(|pinned| json!({ "source": pinned.module }));
    tell_thread(db, &member, &board, &card.id, "created", source).await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    let around = Around::of(db, std::slice::from_ref(&card)).await?;
    let answer = answer_of("item", around.shown(&card));
    Ok((StatusCode::CREATED, answer).into_response())
}

async fn add_sent(
    db: &ADb,
    member: &InGuild,
    board: &Board,
    body: &Value,
) -> Result<(card::Model, Option<Pinned>), Failure> {
    let list = &board.list;
    let (steps, cards_left) = tokio::join!(steps_of(db, &list.id), check_cards_left(db, &list.id));
    let steps = steps?;
    cards_left?;
    let kind = known_value(body.get("type"), &CARD_KINDS).unwrap_or(CARD_KINDS[0]);
    // A sub-task made from the card of its parent: in the same list only.
    let parent_id = match body.get("parentId").and_then(Value::as_str) {
        Some(parent_id) => Some(parent_in(db, list, parent_id).await?),
        None => None,
    };
    let pinned = if body.get("sourceModule").is_some() || body.get("sourceId").is_some() {
        Some(pinned_in(db, &member.guild_id, board, body).await?)
    } else {
        None
    };
    let title = non_empty_text(body.get("title"), LONGEST_TITLE)
        .or_else(|| pinned.as_ref().map(|pinned| pinned.title.clone()))
        .filter(|title| !title.is_empty())
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_card_title_missing"))?;

    // A task of the planning comes in the step of how far it is.
    let wanted = match body.get("columnId").and_then(Value::as_str) {
        Some(step_id) => Some(step_id),
        None => pinned
            .as_ref()
            .and_then(|pinned| pinned.progress.as_ref())
            .and_then(|progress| planning_tasks::step_for(&steps, progress)),
    };
    let step = steps
        .iter()
        .find(|step| Some(step.id.as_str()) == wanted)
        .or(steps.first())
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_no_step"))?;
    let transaction = db.begin().await?;
    let number = hold_list(&transaction, &list.id).await?;
    // The cards are counted again now that the list is held: nothing can be added meanwhile.
    check_cards_left(&transaction, &list.id).await?;
    check_room(&transaction, step, None).await?;
    list::Entity::update_many()
        .set(list::ActiveModel {
            next_number: Set(number + 1),
            updated_at: Set(now()),
            ..Default::default()
        })
        .filter(list::Column::Id.eq(list.id.as_str()))
        .exec(&transaction)
        .await?;
    let from_planning = pinned.as_ref().filter(|pinned| pinned.module == TASKS);
    let card = card::ActiveModel {
        list_id: Set(list.id.clone()),
        guild_id: Set(board.data_id.clone()),
        column_id: Set(step.id.clone()),
        number: Set(number),
        kind: Set(kind.to_string()),
        parent_id: Set(parent_id),
        title: Set(title),
        position: Set(end_of(&transaction, &step.id).await?),
        description: Set(pinned
            .as_ref()
            .and_then(|pinned| pinned.description.clone())),
        priority: Set(pinned
            .as_ref()
            .and_then(|pinned| pinned.priority)
            .map(str::to_string)),
        due_date: Set(pinned.as_ref().and_then(|pinned| pinned.due_date)),
        source_module: Set(pinned.as_ref().map(|pinned| pinned.module.to_string())),
        source_id: Set(pinned.as_ref().map(|pinned| pinned.id.clone())),
        staff_task_id: Set(from_planning.map(|task| task.id.clone())),
        created_by_id: Set(member.session.user_id.clone()),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    let mut changed_task = None;
    if let Some(task) = from_planning {
        let progress = progress_in(&steps, &step.id);
        if task.progress.as_ref() != Some(&progress) {
            planning_tasks::set_progress(&transaction, &task.id, progress).await?;
            changed_task = Some(task.id.clone());
        }
    }
    transaction.commit().await?;
    tell_finished(db, changed_task.as_slice()).await;
    Ok((card, pinned))
}

async fn check_cards_left<C: ConnectionTrait>(db: &C, list_id: &str) -> Result<(), Failure> {
    let cards = search!(card::Entity => ListId eq list_id)
        .into_select()
        .count(db)
        .await?;
    if cards < MOST_CARDS {
        return Ok(());
    }
    let why = tf("api.list_card_limit", &[MOST_CARDS]);
    Err(Failure::refused(StatusCode::BAD_REQUEST, &why))
}

/// The card `id` of the list, as the parent of another.
pub(super) async fn parent_in(db: &ADb, list: &list::Model, id: &str) -> Result<String, Failure> {
    search!(card::Entity => Id eq id, ListId eq list.id.as_str())
        .into_select()
        .select_only()
        .column(card::Column::Id)
        .into_tuple::<String>()
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_parent_not_found"))
}

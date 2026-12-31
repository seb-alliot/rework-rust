//! `/doing-lists/{list_id}/columns`: the steps a card goes through.
use runique::prelude::serde_json::Value;
use runique::sea_orm::{ActiveValue::Unchanged, TransactionTrait};
use runique::{prelude::*, translation::tf};

use super::{
    Board, Doing, ListInPath, MOST_STEPS, answer_of, answer_ok,
    finished_tasks::tell_finished,
    note,
    planning_tasks::{follow_steps, steps_of},
    refused,
    sent::{self, LONGEST_NAME, non_empty_text},
    shown,
};
use base_bot::told::live_updates;
use base_database::{db::now, places::numbered};
use base_web::{
    request::{JsonBody, non_empty},
    response::Failure,
};
use entities_team::{doing_list as list, doing_list_column as step, doing_list_item as card};
use guild_core::access::Own;

#[derive(Deserialize)]
pub struct StepInPath {
    list_id: String,
    column_id: String,
}

/// Holds the list until the transaction ends, and gives the number of its next
/// card: what is counted meanwhile (cards, steps, room in a step) can't be
/// passed by another request.
pub async fn hold_list<C: ConnectionTrait>(db: &C, list_id: &str) -> Result<i32, DbErr> {
    let next_number = list::Entity::find_by_id(list_id)
        .select_only()
        .column(list::Column::NextNumber)
        .lock(sea_query::LockType::NoKeyUpdate)
        .into_tuple::<i32>()
        .one(db)
        .await?;
    next_number.ok_or_else(|| DbErr::RecordNotFound(format!("doing list {list_id}")))
}

/// Refuses a card more in a step that is full. `but` is the card being moved
/// there: it doesn't count.
pub async fn check_room<C: ConnectionTrait>(
    db: &C,
    step: &step::Model,
    but: Option<&str>,
) -> Result<(), Failure> {
    let Some(limit) = step.wip_limit.filter(|limit| *limit != 0) else {
        return Ok(());
    };
    let mut held = search!(card::Entity => ColumnId eq step.id.as_str());
    if let Some(card_id) = but {
        held = held.filter(card::Column::Id.ne(card_id));
    }
    if held.into_select().count(db).await? < u64::try_from(limit).unwrap_or(0) {
        return Ok(());
    }
    let why = tf(
        "api.list_step_full",
        &[step.name.clone(), limit.to_string()],
    );
    Err(Failure::refused(StatusCode::CONFLICT, &why))
}

/// Where the next card put in a step goes: after its last one.
pub async fn end_of<C: ConnectionTrait>(db: &C, step_id: &str) -> Result<i32, DbErr> {
    let last = search!(card::Entity => ColumnId eq step_id, desc Position)
        .into_select()
        .select_only()
        .column(card::Column::Position)
        .into_tuple::<i32>()
        .one(db)
        .await?;
    Ok(last.map_or(0, |last| last + 1))
}

/// `PUT /doing-lists/{list_id}/columns/order`: `ids` names every step, in the
/// order wanted.
pub async fn reorder(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ListInPath { list_id }): Path<ListInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &list_id, Doing::Writing).await?;
    let list_id = board.list.id.as_str();
    let steps = steps_of(db, list_id).await?;
    let ids: Vec<&str> = body
        .get("ids")
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(Value::as_str)
        .collect();
    let names_each_once = ids.len() == steps.len()
        && steps
            .iter()
            .all(|step| ids.iter().filter(|id| **id == step.id).count() == 1);
    if !names_each_once {
        return Err(refused(
            StatusCode::BAD_REQUEST,
            "api.list_step_order_invalid",
        ));
    }
    let transaction = db.begin().await?;
    let places: Vec<(&str, i32)> = ids.into_iter().zip(0..).collect();
    numbered::<step::Entity>(
        step::Column::Id,
        step::Column::Position,
        Some(step::Column::UpdatedAt),
        &places,
    )
    .exec(&transaction)
    .await?;
    let finished = follow_steps(&transaction, list_id).await?;
    transaction.commit().await?;
    tell_finished(db, &finished).await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    let steps = steps_of(db, list_id).await?;
    let steps: Vec<_> = steps.iter().map(shown::step).collect();
    Ok(answer_of("columns", steps))
}

/// `POST /doing-lists/{list_id}/columns`: a step more, after the others.
pub async fn add(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(ListInPath { list_id }): Path<ListInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &list_id, Doing::Writing).await?;
    let step = add_sent(db, &board, &body).await?;
    let details = format!("« {} » dans « {} ».", step.name, board.list.name);
    note(db, &member, "Nouvelle étape", &details).await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    let answer = answer_of("column", shown::written_step(&step));
    Ok((StatusCode::CREATED, answer).into_response())
}

async fn add_sent(db: &ADb, board: &Board, body: &Value) -> Result<step::Model, Failure> {
    let name = name_in(body)?;
    let limit = body.get("wipLimit").map(sent::step_limit);
    let transaction = db.begin().await?;
    hold_list(&transaction, &board.list.id).await?;
    let steps = steps_of(&transaction, &board.list.id).await?;
    if steps.len() >= MOST_STEPS {
        let why = tf("api.list_step_limit", &[MOST_STEPS]);
        return Err(Failure::refused(StatusCode::BAD_REQUEST, &why));
    }
    let step = step::ActiveModel {
        list_id: Set(board.list.id.clone()),
        guild_id: Set(board.data_id.clone()),
        name: Set(name),
        position: Set(steps.last().map_or(0, |last| last.position + 1)),
        // A limit that can't be read is no limit.
        wip_limit: Set(limit.and_then(Result::ok).flatten()),
        is_done: Set(body.get("isDone").and_then(Value::as_bool) == Some(true)),
        ..Default::default()
    }
    .insert(&transaction)
    .await?;
    transaction.commit().await?;
    Ok(step)
}

/// `PATCH /doing-lists/{list_id}/columns/{column_id}`: changes the fields sent.
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<StepInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &path.list_id, Doing::Writing).await?;
    let steps = steps_of(db, &board.list.id).await?;
    let step = find_step(&steps, &path.column_id)?;
    let mut changes = step::ActiveModel {
        id: Unchanged(step.id.clone()),
        updated_at: Set(now()),
        ..Default::default()
    };
    if body.get("name").is_some() {
        changes.name = Set(name_in(&body)?);
    }
    if let Some(limit) = body.get("wipLimit") {
        let limit = sent::step_limit(limit)
            .map_err(|_| refused(StatusCode::BAD_REQUEST, "api.list_step_wip_invalid"))?;
        changes.wip_limit = Set(limit);
    }
    let is_done = body.get("isDone").and_then(Value::as_bool);
    if let Some(is_done) = is_done {
        changes.is_done = Set(is_done);
    }
    let transaction = db.begin().await?;
    let changed = changes.update(&transaction).await?;
    let finished = if is_done.is_some_and(|is_done| is_done != step.is_done) {
        follow_steps(&transaction, &board.list.id).await?
    } else {
        Vec::new()
    };
    transaction.commit().await?;
    tell_finished(db, &finished).await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(answer_of("column", shown::written_step(&changed)))
}

#[derive(Deserialize)]
pub struct Emptied {
    /// The step that takes the cards of the one removed: the first otherwise.
    #[serde(default, rename = "moveTo", deserialize_with = "non_empty")]
    move_to: Option<String>,
}

/// `DELETE /doing-lists/{list_id}/columns/{column_id}?moveTo=`: its cards go
/// to another step.
pub async fn remove(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<StepInPath>,
    Query(emptied): Query<Emptied>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &path.list_id, Doing::Removing).await?;
    let steps = steps_of(db, &board.list.id).await?;
    let step = find_step(&steps, &path.column_id)?;
    let mut others = steps.iter().filter(|other| other.id != step.id);
    let chosen = emptied.move_to.as_deref();
    let target = others
        .clone()
        .find(|other| Some(other.id.as_str()) == chosen)
        .or_else(|| others.next())
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_step_last"))?;

    let transaction = db.begin().await?;
    hold_list(&transaction, &board.list.id).await?;
    let moved: Vec<String> = search!(card::Entity => ColumnId eq step.id.as_str(), asc Position)
        .into_select()
        .select_only()
        .column(card::Column::Id)
        .into_tuple::<String>()
        .all(&transaction)
        .await?;
    let end = end_of(&transaction, &target.id).await?;
    if !moved.is_empty() {
        let places: Vec<(&str, i32)> = moved.iter().map(String::as_str).zip(end..).collect();
        numbered::<card::Entity>(
            card::Column::Id,
            card::Column::Position,
            Some(card::Column::UpdatedAt),
            &places,
        )
        .col_expr(card::Column::ColumnId, Expr::value(target.id.as_str()))
        .exec(&transaction)
        .await?;
    }
    step::Entity::delete_by_id(step.id.as_str())
        .exec(&transaction)
        .await?;
    let finished = follow_steps(&transaction, &board.list.id).await?;
    transaction.commit().await?;
    tell_finished(db, &finished).await;

    let details = format!(
        "« {} » de « {} », cartes passées dans « {} ».",
        step.name, board.list.name, target.name
    );
    note(db, &member, "Suppression étape", &details).await;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(answer_ok())
}

/// The step `id` among those of the list.
fn find_step<'a>(steps: &'a [step::Model], id: &str) -> Result<&'a step::Model, Failure> {
    steps
        .iter()
        .find(|step| step.id == id)
        .ok_or_else(|| refused(StatusCode::NOT_FOUND, "api.list_step_not_found"))
}

/// The name of the step `id`, as the thread of a card tells it.
pub fn name_among<'a>(steps: &'a [step::Model], id: &str) -> &'a str {
    let step = steps.iter().find(|step| step.id == id);
    step.map_or("?", |step| step.name.as_str())
}

fn name_in(body: &Value) -> Result<String, Failure> {
    non_empty_text(body.get("name"), LONGEST_NAME)
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_step_name_missing"))
}

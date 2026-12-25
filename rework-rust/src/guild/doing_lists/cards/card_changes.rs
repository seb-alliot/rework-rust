//! Changing a card and giving it to members.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    utils::aliases::ADb,
};
use sea_orm::{ActiveValue::Unchanged, TransactionTrait};

use super::{CardInPath, DEEPEST, LONGEST_DESCRIPTION, new_card::parent_in, place_card};
use crate::{
    Board, Doing, note,
    planning_tasks::{self, progress_in, steps_of},
    refused,
    sent::{self, CARD_KINDS, LONGEST_TITLE, PRIORITIES, TASKS, known_value, non_empty_text},
    shown,
    steps::{check_room, hold_list, name_among},
    tell_thread,
};
use base::{
    bot::told::live_updates,
    common::web::{request::JsonBody, response::Failure},
};
use entities_team::{
    doing_list as list, doing_list_item as card, staff_member, staff_task as task,
};
use guild_core::access::Own;

/// Who a request gives a card to.
enum Given {
    Nobody,
    To(Box<staff_member::Model>),
}

/// `PATCH /doing-lists/{list_id}/items/{item_id}`: changes the fields sent,
/// moves the card (`columnId`, `index`), gives it to a member of the staff
/// (`assigneeId`) or takes it back (`null`).
pub async fn change(
    Extension(engine): Extension<AEngine>,
    Own(member): Own,
    Path(path): Path<CardInPath>,
    JsonBody(body): JsonBody,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let board = Board::open(db, &member, &path.list_id, Doing::Writing).await?;
    let before = board.card(db, &path.item_id).await?;
    let list = &board.list;
    let steps = steps_of(db, &list.id).await?;

    let (changes, fields) = changes_in(db, list, &before, &body).await?;
    let moved_to = match body.get("columnId") {
        Some(sent) => {
            let found = steps
                .iter()
                .find(|step| Some(step.id.as_str()) == sent.as_str());
            Some(found.ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_step_not_found"))?)
        }
        None => None,
    };
    let changes_step = moved_to.filter(|step| step.id != before.column_id);
    if let Some(step) = changes_step {
        check_room(db, step, Some(&before.id)).await?;
    }
    let index = sent::whole_number(body.get("index"));
    let given = given_in(db, &board, &before, &body).await?;

    let transaction = db.begin().await?;
    if !fields.is_empty() {
        changes.update(&transaction).await?;
    }
    if moved_to.is_some() || index.is_some() {
        if let Some(step) = changes_step {
            hold_list(&transaction, &list.id).await?;
            check_room(&transaction, step, Some(&before.id)).await?;
        }
        let step_id = moved_to.map_or(before.column_id.as_str(), |step| step.id.as_str());
        place_card(&transaction, &before.id, step_id, index).await?;
    }
    transaction.commit().await?;

    let mut card = board.card(db, &before.id).await?;
    // Who a card is given to is held by a task of the planning: taking the card
    // back removes the task, giving a card that has none makes one.
    match (&given, card.staff_task_id.clone()) {
        (Some(Given::Nobody), Some(task_id)) => {
            task::Entity::delete_by_id(task_id).exec(db).await?;
            card.staff_task_id = None;
            let details = format!("« {} » dans « {} ».", card.title, list.name);
            note(db, &member, "Attribution retirée", &details).await;
        }
        (Some(Given::To(assignee)), Some(task_id)) => {
            task::ActiveModel {
                id: Unchanged(task_id),
                assignee_id: Set(assignee.id.clone()),
                ..Default::default()
            }
            .update(db)
            .await?;
            let details = format!("« {} » dans « {} ».", card.title, list.name);
            note(db, &member, "Carte réattribuée", &details).await;
        }
        (Some(Given::To(assignee)), None) => {
            let task = planning_tasks::give(db, &member, &board.data_id, &card, assignee).await?;
            card::ActiveModel {
                id: Unchanged(card.id.clone()),
                staff_task_id: Set(Some(task.id.clone())),
                ..Default::default()
            }
            .update(db)
            .await?;
            card.staff_task_id = Some(task.id);
            let details = format!("« {} » dans « {} ».", card.title, list.name);
            note(db, &member, "Carte attribuée", &details).await;
        }
        (Some(Given::Nobody) | None, _) => {}
    }

    // The thread of the card: what changed, a new place in its step aside.
    if card.column_id != before.column_id {
        let places = json!({
            "from": name_among(&steps, &before.column_id),
            "to": name_among(&steps, &card.column_id),
        });
        tell_thread(db, &member, &board, &card.id, "moved", Some(places)).await;
    }
    match &given {
        Some(Given::To(assignee)) => {
            let name = [&assignee.display_name, &assignee.username]
                .into_iter()
                .flatten()
                .find(|name| !name.is_empty());
            let name = json!({ "name": name.map_or("", String::as_str) });
            tell_thread(db, &member, &board, &card.id, "assigned", Some(name)).await;
        }
        Some(Given::Nobody) if before.staff_task_id.is_some() => {
            tell_thread(db, &member, &board, &card.id, "unassigned", None).await;
        }
        _ => {}
    }
    if !fields.is_empty() {
        let fields = json!({ "fields": fields });
        tell_thread(db, &member, &board, &card.id, "updated", Some(fields)).await;
    }

    // The task follows the card: its title, its details, how far it is.
    if let Some(task_id) = card.staff_task_id.clone() {
        task::ActiveModel {
            id: Unchanged(task_id),
            title: Set(card.title.clone()),
            description: Set(card.description.clone()),
            priority: Set(planning_tasks::priority_of(&card)),
            due_date: Set(card.due_date),
            status: Set(progress_in(&steps, &card.column_id)),
            ..Default::default()
        }
        .update(db)
        .await?;
    }
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    let card = board.card(db, &before.id).await?;
    Ok(Json(json!({ "item": shown::card(db, &card).await? })).into_response())
}

/// The fields of the card the request changes, and their names as the thread of
/// the card tells them.
async fn changes_in(
    db: &ADb,
    list: &list::Model,
    card: &card::Model,
    body: &Value,
) -> Result<(card::ActiveModel, Vec<&'static str>), Failure> {
    let invalid = |why: &str| refused(StatusCode::BAD_REQUEST, why);
    let mut changes = card::ActiveModel {
        id: Unchanged(card.id.clone()),
        ..Default::default()
    };
    let mut fields = Vec::new();
    if body.get("title").is_some() {
        let title = non_empty_text(body.get("title"), LONGEST_TITLE);
        changes.title = Set(title.ok_or_else(|| invalid("api.list_card_title_missing"))?);
        fields.push("title");
    }
    if body.get("description").is_some() {
        changes.description = Set(non_empty_text(body.get("description"), LONGEST_DESCRIPTION));
        fields.push("description");
    }
    if let Some(sent) = body.get("priority") {
        let priority = known_value(Some(sent), &PRIORITIES);
        if priority.is_none() && !sent.is_null() {
            return Err(invalid("api.list_priority_unknown"));
        }
        changes.priority = Set(priority.map(str::to_string));
        fields.push("priority");
    }
    if let Some(sent) = body.get("dueDate") {
        let due_date = sent::due_date(sent);
        changes.due_date = Set(due_date.map_err(|_| invalid("api.list_due_date_unreadable"))?);
        fields.push("dueDate");
    }
    if body.get("labels").is_some() {
        changes.labels = Set(Some(sent::labels(body.get("labels"))));
        fields.push("labels");
    }
    if body.get("checklist").is_some() {
        changes.checklist = Set(sent::checklist(body.get("checklist")));
        fields.push("checklist");
    }
    if body.get("type").is_some() {
        let kind = known_value(body.get("type"), &CARD_KINDS);
        changes.kind = Set(kind
            .ok_or_else(|| invalid("api.list_card_kind_unknown"))?
            .to_string());
        fields.push("type");
    }
    if let Some(sent) = body.get("estimate") {
        let estimate = sent::estimate(sent);
        changes.estimate = Set(estimate.map_err(|_| invalid("api.list_estimate_invalid"))?);
        fields.push("estimate");
    }
    if let Some(sent) = body.get("parentId") {
        changes.parent_id = Set(if sent.is_null() {
            None
        } else {
            let missing = || invalid("api.list_parent_not_found");
            let parent_id = parent_in(db, list, sent.as_str().ok_or_else(missing)?).await?;
            // Up the parents of the one wanted: finding the card there would
            // make a loop.
            let mut above = Some(parent_id.clone());
            for _ in 0..DEEPEST {
                let Some(id) = above else {
                    break;
                };
                if id == card.id {
                    return Err(invalid("api.list_parent_loop"));
                }
                above = card::Entity::find_by_id(id)
                    .select_only()
                    .column(card::Column::ParentId)
                    .into_tuple::<Option<String>>()
                    .one(db)
                    .await?
                    .flatten();
            }
            Some(parent_id)
        });
        fields.push("parentId");
    }
    Ok((changes, fields))
}

/// Who the request gives the card to; `None` when it doesn't say.
async fn given_in(
    db: &ADb,
    board: &Board,
    card: &card::Model,
    body: &Value,
) -> Result<Option<Given>, Failure> {
    let Some(sent) = body.get("assigneeId") else {
        return Ok(None);
    };
    if sent.is_null() {
        if card.source_module.as_deref() == Some(TASKS) {
            return Err(refused(
                StatusCode::BAD_REQUEST,
                "api.list_task_keeps_assignee",
            ));
        }
        return Ok(Some(Given::Nobody));
    }
    let Some(id) = sent.as_str() else {
        return Ok(None);
    };
    let assignee = staff_member::Entity::find_by_id(id)
        .filter(staff_member::Column::GuildId.eq(board.data_id.as_str()))
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_assignee_not_staff"))?;
    Ok(Some(Given::To(Box::new(assignee))))
}

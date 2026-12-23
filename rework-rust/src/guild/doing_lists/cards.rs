//! `/doing-lists/{list_id}/items`: the cards of a list. A card is free, or
//! pins an element of a linked module or a task of the planning.
use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, translation::tf, utils::aliases::ADb};
use sea_orm::{ActiveValue::Unchanged, TransactionTrait};

use super::{
    Board, Doing, ListInPath, note, ok,
    planning_tasks::{self, progress_in, steps_of},
    refused,
    sent::{self, CARD_KINDS, LONGEST_TITLE, MODULES, PRIORITIES, TASKS, one_of, written},
    shown,
    steps::{check_room, end_of, hold_list, name_among},
    tell_thread,
};
use crate::{
    common::{db::now, request::JsonBody, response::Failure, sent_values::cut},
    entities::{
        doing_list as list, doing_list_item as card, staff_member,
        staff_task::{self as task, TaskStatus},
        suggestion, ticket,
    },
    guild::access::{InGuild, Own},
    routes::bot_rust::live_updates,
};

const MOST_CARDS: u64 = 500;
const LONGEST_DESCRIPTION: usize = 4000;
/// How far up a card's parents are followed to find a loop.
const DEEPEST: usize = 50;

#[derive(Deserialize)]
pub struct CardInPath {
    pub(super) list_id: String,
    pub(super) item_id: String,
}

/// What a card takes from the element it pins.
struct Pinned {
    module: &'static str,
    id: String,
    title: String,
    description: Option<String>,
    priority: Option<&'static str>,
    due_date: Option<NaiveDateTime>,
    /// How far the task of the planning is.
    progress: Option<TaskStatus>,
}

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
    let answer = json!({ "item": shown::card(db, &card).await? });
    Ok((StatusCode::CREATED, Json(answer)).into_response())
}

async fn add_sent(
    db: &ADb,
    member: &InGuild,
    board: &Board,
    body: &Value,
) -> Result<(card::Model, Option<Pinned>), Failure> {
    let list = &board.list;
    let steps = steps_of(db, &list.id).await?;
    check_cards_left(db, &list.id).await?;
    let kind = one_of(body.get("type"), &CARD_KINDS).unwrap_or(CARD_KINDS[0]);
    // A sub-task made from the card of its parent: in the same list only.
    let parent_id = match body.get("parentId").and_then(Value::as_str) {
        Some(parent_id) => Some(parent_in(db, list, parent_id).await?),
        None => None,
    };
    let pinned = if body.get("sourceModule").is_some() || body.get("sourceId").is_some() {
        Some(pinned_in(db, board, body).await?)
    } else {
        None
    };
    let title = written(body.get("title"), LONGEST_TITLE)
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
    check_room(db, step, None).await?;

    let transaction = db.begin().await?;
    let number = hold_list(&transaction, &list.id).await?;
    // Again now that the list is held: nothing can be added meanwhile.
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
    transaction.commit().await?;

    if let Some(task) = from_planning {
        let progress = progress_in(&steps, &step.id);
        if task.progress.as_ref() != Some(&progress) {
            planning_tasks::set_progress(db, &task.id, progress).await?;
        }
    }
    Ok((card, pinned))
}

async fn check_cards_left<C: ConnectionTrait>(db: &C, list_id: &str) -> Result<(), Failure> {
    let cards = card::Entity::find()
        .filter(card::Column::ListId.eq(list_id))
        .count(db)
        .await?;
    if cards < MOST_CARDS {
        return Ok(());
    }
    let why = tf("api.list_card_limit", &[MOST_CARDS]);
    Err(Failure::refused(StatusCode::BAD_REQUEST, &why))
}

/// The card `id` of the list, as the parent of another.
async fn parent_in(db: &ADb, list: &list::Model, id: &str) -> Result<String, Failure> {
    card::Entity::find_by_id(id)
        .select_only()
        .column(card::Column::Id)
        .filter(card::Column::ListId.eq(list.id.as_str()))
        .into_tuple::<String>()
        .one(db)
        .await?
        .ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_parent_not_found"))
}

/// The element the request pins. It is read on the member's server: one of
/// another server isn't found.
async fn pinned_in(db: &ADb, board: &Board, body: &Value) -> Result<Pinned, Failure> {
    let list = &board.list;
    let data_id = board.data_id.as_str();
    let sent = body.get("sourceModule");
    let linked = one_of(sent, &MODULES).filter(|module| {
        list.modules
            .iter()
            .flatten()
            .any(|linked| linked.as_str() == *module)
    });
    let module = if sent.and_then(Value::as_str) == Some(TASKS) {
        TASKS
    } else {
        linked.ok_or_else(|| refused(StatusCode::BAD_REQUEST, "api.list_source_not_linked"))?
    };
    let missing = || refused(StatusCode::NOT_FOUND, "api.list_source_not_found");
    let id = written(body.get("sourceId"), 64).ok_or_else(missing)?;

    let mut pinned = Pinned {
        module,
        id,
        title: String::new(),
        description: None,
        priority: None,
        due_date: None,
        progress: None,
    };
    let id = pinned.id.as_str();
    match module {
        "suggestions" => {
            let content = suggestion::Entity::find_by_id(id)
                .select_only()
                .column(suggestion::Column::Content)
                .filter(suggestion::Column::GuildId.eq(data_id))
                .into_tuple::<String>()
                .one(db)
                .await?
                .ok_or_else(missing)?;
            pinned.title = on_one_line(&content);
        }
        "tickets" => {
            let (reason, username) = ticket::Entity::find_by_id(id)
                .select_only()
                .columns([ticket::Column::Reason, ticket::Column::Username])
                .filter(ticket::Column::GuildId.eq(data_id))
                .into_tuple::<(String, String)>()
                .one(db)
                .await?
                .ok_or_else(missing)?;
            pinned.title = format!("{reason} ({username})");
        }
        _ => {
            let task = task::Entity::find_by_id(id)
                .filter(task::Column::GuildId.eq(data_id))
                .one(db)
                .await?
                .ok_or_else(missing)?;
            pinned.title = task.title;
            pinned.description = task.description;
            pinned.priority = Some(task.priority.db_value());
            pinned.due_date = task.due_date;
            pinned.progress = Some(task.status);
        }
    }
    pinned.title = cut(&pinned.title, LONGEST_TITLE).to_string();

    let mut already = card::Entity::find()
        .select_only()
        .column(card::Column::ListId);
    already = if module == TASKS {
        // A task is on one card only, whatever the list.
        already.filter(card::Column::StaffTaskId.eq(id))
    } else {
        already
            .filter(card::Column::ListId.eq(list.id.as_str()))
            .filter(card::Column::SourceModule.eq(module))
            .filter(card::Column::SourceId.eq(id))
    };
    if let Some(list_id) = already.into_tuple::<String>().one(db).await? {
        let name = list::Entity::find_by_id(list_id)
            .select_only()
            .column(list::Column::Name)
            .into_tuple::<String>()
            .one(db)
            .await?;
        let why = tf("api.list_card_already_in", &[name.unwrap_or_default()]);
        return Err(Failure::refused(StatusCode::CONFLICT, &why));
    }
    Ok(pinned)
}

/// `text` with each run of spaces and line breaks as one space.
fn on_one_line(text: &str) -> String {
    let mut line = String::with_capacity(text.len());
    let mut in_spaces = false;
    for character in text.chars() {
        if !character.is_whitespace() {
            line.push(character);
        } else if !in_spaces {
            line.push(' ');
        }
        in_spaces = character.is_whitespace();
    }
    line
}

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
        place(&transaction, &before.id, step_id, index).await?;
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
        let title = written(body.get("title"), LONGEST_TITLE);
        changes.title = Set(title.ok_or_else(|| invalid("api.list_card_title_missing"))?);
        fields.push("title");
    }
    if body.get("description").is_some() {
        changes.description = Set(written(body.get("description"), LONGEST_DESCRIPTION));
        fields.push("description");
    }
    if let Some(sent) = body.get("priority") {
        let priority = one_of(Some(sent), &PRIORITIES);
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
        let kind = one_of(body.get("type"), &CARD_KINDS);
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

/// Puts the card at `index` of the step, at its end without one, and numbers
/// the others again.
async fn place<C: ConnectionTrait>(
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
    for (position, (id, current)) in others.iter().enumerate() {
        // The cards from `index` on leave it its place.
        let position = (position + usize::from(position >= index)) as i32;
        if *current != position {
            card::ActiveModel {
                id: Unchanged(id.clone()),
                position: Set(position),
                ..Default::default()
            }
            .update(db)
            .await?;
        }
    }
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
    let card = board.card(db, &path.item_id).await?;
    card::Entity::delete_by_id(card.id).exec(db).await?;
    live_updates::tell_pages(&member.guild_id, live_updates::PLANNING);
    Ok(ok())
}

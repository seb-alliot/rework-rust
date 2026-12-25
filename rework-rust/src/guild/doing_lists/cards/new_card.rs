//! Adding a card, free or pinned to an element.
use runique::prelude::Serialize;
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::tf,
    utils::aliases::ADb,
};
use sea_orm::TransactionTrait;

use crate::{
    Board, Doing, ListInPath,
    planning_tasks::{self, progress_in, steps_of},
    refused,
    sent::{CARD_KINDS, LONGEST_TITLE, MODULES, TASKS, known_value, non_empty_text},
    shown,
    steps::{check_room, end_of, hold_list},
    tell_thread,
};
use base::{
    bot::told::live_updates,
    common::{
        database::db::now,
        web::{request::JsonBody, response::Failure, sent_values::cut_text},
    },
};
use entities_community_life::suggestion;
use entities_support::ticket;
use entities_team::{
    doing_list as list, doing_list_item as card, staff_task as task, staff_task::TaskStatus,
};
use guild_core::access::{InGuild, Own};

const MOST_CARDS: u64 = 500;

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

#[derive(Serialize)]
pub struct AddedCard {
    pub item: Value,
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
    let answer = AddedCard {
        item: shown::card(db, &card).await?,
    };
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
    let kind = known_value(body.get("type"), &CARD_KINDS).unwrap_or(CARD_KINDS[0]);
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
pub(super) async fn parent_in(db: &ADb, list: &list::Model, id: &str) -> Result<String, Failure> {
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
    let linked = known_value(sent, &MODULES).filter(|module| {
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
    let id = non_empty_text(body.get("sourceId"), 64).ok_or_else(missing)?;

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
    pinned.title = cut_text(&pinned.title, LONGEST_TITLE).to_string();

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

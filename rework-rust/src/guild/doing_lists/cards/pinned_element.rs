//! The element of another module a card pins.
use runique::sea_orm::{JoinType, RelationDef};
use runique::{
    aliases::ADb,
    prelude::{serde_json::Value, *},
    translation::tf,
};

use crate::{
    Board, refused,
    sent::{LONGEST_TITLE, MODULES, TASKS, known_value, non_empty_text},
};
use base_web::response::Failure;
use base_writing::sent_values::cut_text;
use entities_community_life::suggestion;
use entities_support::ticket;
use entities_team::{
    doing_list as list, doing_list_item as card, staff_task as task,
    staff_task::{TaskPriority, TaskStatus},
};
use guild_core::network::data_server_of;

/// A task of the planning, as a card takes it.
type PlannedTask = (
    String,
    Option<String>,
    TaskPriority,
    Option<NaiveDateTime>,
    TaskStatus,
);

/// What a card takes from the element it pins.
pub(super) struct Pinned {
    pub(super) module: &'static str,
    pub(super) id: String,
    pub(super) title: String,
    pub(super) description: Option<String>,
    pub(super) priority: Option<&'static str>,
    pub(super) due_date: Option<NaiveDateTime>,
    /// How far the task of the planning is.
    pub(super) progress: Option<TaskStatus>,
}

/// The element the request pins. It is read on the member's server: one of
/// another server isn't found.
pub(super) async fn pinned_in(
    db: &ADb,
    guild_id: &str,
    board: &Board,
    body: &Value,
) -> Result<Pinned, Failure> {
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
            let content = search!(suggestion::Entity => Id eq id, GuildId eq data_id)
                .into_select()
                .select_only()
                .column(suggestion::Column::Content)
                .into_tuple::<String>()
                .one(db)
                .await?
                .ok_or_else(missing)?;
            pinned.title = on_one_line(&content);
        }
        "tickets" => {
            let ticket_data_id = data_server_of(db, guild_id, ticket::Entity).await;
            let (reason, username) = search!(ticket::Entity => Id eq id, GuildId eq ticket_data_id)
                .into_select()
                .select_only()
                .columns([ticket::Column::Reason, ticket::Column::Username])
                .into_tuple::<(String, String)>()
                .one(db)
                .await?
                .ok_or_else(missing)?;
            pinned.title = format!("{reason} ({username})");
        }
        _ => {
            let (title, description, priority, due_date, status) = search!(task::Entity =>
                Id eq id, GuildId eq data_id)
            .into_select()
            .select_only()
            .columns([
                task::Column::Title,
                task::Column::Description,
                task::Column::Priority,
                task::Column::DueDate,
                task::Column::Status,
            ])
            .into_tuple::<PlannedTask>()
            .one(db)
            .await?
            .ok_or_else(missing)?;
            pinned.title = title;
            pinned.description = description;
            pinned.priority = Some(priority.db_value());
            pinned.due_date = due_date;
            pinned.progress = Some(status);
        }
    }
    pinned.title = cut_text(&pinned.title, LONGEST_TITLE).to_string();

    let to_list: RelationDef = card::Entity::belongs_to(list::Entity)
        .from(card::Column::ListId)
        .to(list::Column::Id)
        .into();
    // The name of the list that already has it.
    let mut already = card::Entity::find()
        .select_only()
        .column(list::Column::Name)
        .join(JoinType::InnerJoin, to_list);
    already = if module == TASKS {
        // A task is on one card only, whatever the list.
        already.filter(card::Column::StaffTaskId.eq(id))
    } else {
        already
            .filter(card::Column::ListId.eq(list.id.as_str()))
            .filter(card::Column::SourceModule.eq(module))
            .filter(card::Column::SourceId.eq(id))
    };
    if let Some(name) = already.into_tuple::<String>().one(db).await? {
        let why = tf("api.list_card_already_in", &[name]);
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

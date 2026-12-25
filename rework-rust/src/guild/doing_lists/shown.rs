//! The lists, their steps and their cards as the dashboard reads them.
use runique::prelude::Serialize;
use runique::prelude::serde_json::{Value, json};
use runique::prelude::*;

use base::common::writing::format::iso_date;
use entities_team::{
    doing_list as list, doing_list_column as step, doing_list_event as event,
    doing_list_item as card, staff_member, staff_task as task,
};

/// What the thread of a card calls a comment.
pub const COMMENT: &str = "comment";

pub fn list(list: &list::Model) -> Value {
    json!({
        "id": list.id,
        "guildId": list.guild_id,
        "name": list.name,
        "description": list.description,
        "modules": list.modules.as_deref().unwrap_or_default(),
        "key": list.key,
        "nextNumber": list.next_number,
        "createdById": list.created_by_id,
        "createdAt": iso_date(&list.created_at),
        "updatedAt": iso_date(&list.updated_at),
    })
}

/// A step among those of its list.
pub fn step(step: &step::Model) -> Value {
    json!({
        "id": step.id,
        "name": step.name,
        "position": step.position,
        "wipLimit": step.wip_limit,
        "isDone": step.is_done,
    })
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownStep<'a> {
    pub id: &'a str,
    pub list_id: &'a str,
    pub guild_id: &'a str,
    pub name: &'a str,
    pub position: i32,
    pub wip_limit: Option<i32>,
    pub is_done: bool,
    pub created_at: String,
    pub updated_at: String,
}

/// A step just written, with all it holds.
pub fn written_step(step: &step::Model) -> ShownStep<'_> {
    ShownStep {
        id: &step.id,
        list_id: &step.list_id,
        guild_id: &step.guild_id,
        name: &step.name,
        position: step.position,
        wip_limit: step.wip_limit,
        is_done: step.is_done,
        created_at: iso_date(&step.created_at),
        updated_at: iso_date(&step.updated_at),
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownEvent<'a> {
    pub id: &'a str,
    pub guild_id: &'a str,
    pub item_id: &'a str,
    pub actor_id: &'a str,
    pub actor_name: &'a str,
    pub kind: &'a str,
    pub body: Option<&'a str>,
    pub data: Option<&'a Value>,
    pub created_at: String,
    pub updated_at: String,
}

/// A line of a card's thread.
pub fn event(event: &event::Model) -> ShownEvent<'_> {
    ShownEvent {
        id: &event.id,
        guild_id: &event.guild_id,
        item_id: &event.item_id,
        actor_id: &event.actor_id,
        actor_name: &event.actor_name,
        kind: &event.kind,
        body: event.body.as_deref(),
        data: event.data.as_ref(),
        created_at: iso_date(&event.created_at),
        updated_at: iso_date(&event.updated_at),
    }
}

/// A card with the task of the planning that holds who it is given to, and
/// how many comments it got.
pub async fn card<C: ConnectionTrait>(db: &C, card: &card::Model) -> Result<Value, DbErr> {
    let mut cards = cards(db, std::slice::from_ref(card)).await?;
    Ok(cards.pop().unwrap_or_default())
}

/// The same for several cards, in their order.
pub async fn cards<C: ConnectionTrait>(db: &C, cards: &[card::Model]) -> Result<Vec<Value>, DbErr> {
    if cards.is_empty() {
        return Ok(Vec::new());
    }
    let task_ids: Vec<&str> = cards
        .iter()
        .filter_map(|card| card.staff_task_id.as_deref())
        .collect();
    let tasks = if task_ids.is_empty() {
        Vec::new()
    } else {
        task::Entity::find()
            .filter(task::Column::Id.is_in(task_ids))
            .all(db)
            .await?
    };
    let assignees = if tasks.is_empty() {
        Vec::new()
    } else {
        staff_member::Entity::find()
            .filter(
                staff_member::Column::Id.is_in(tasks.iter().map(|task| task.assignee_id.as_str())),
            )
            .all(db)
            .await?
    };
    let comments: HashMap<String, i64> = event::Entity::find()
        .select_only()
        .column(event::Column::ItemId)
        .column_as(event::Column::Id.count(), "comments")
        .filter(event::Column::ItemId.is_in(cards.iter().map(|card| card.id.as_str())))
        .filter(event::Column::Kind.eq(COMMENT))
        .group_by(event::Column::ItemId)
        .into_tuple::<(String, i64)>()
        .all(db)
        .await?
        .into_iter()
        .collect();

    let task_of = |card: &card::Model| {
        let id = card.staff_task_id.as_deref()?;
        let task = tasks.iter().find(|task| task.id == id)?;
        let assignee = assignees
            .iter()
            .find(|member| member.id == task.assignee_id)?;
        Some(json!({
            "id": task.id,
            "status": task.status.db_value(),
            "assignee": self::assignee(assignee),
        }))
    };
    Ok(cards
        .iter()
        .map(|card| {
            json!({
                "id": card.id,
                "listId": card.list_id,
                "guildId": card.guild_id,
                "columnId": card.column_id,
                "title": card.title,
                "position": card.position,
                "number": card.number,
                "type": card.kind,
                "estimate": card.estimate,
                "parentId": card.parent_id,
                "description": card.description,
                "priority": card.priority,
                "dueDate": card.due_date.as_ref().map(iso_date),
                "labels": card.labels.as_deref().unwrap_or_default(),
                "checklist": card.checklist,
                "sourceModule": card.source_module,
                "sourceId": card.source_id,
                "staffTaskId": card.staff_task_id,
                "createdById": card.created_by_id,
                "createdAt": iso_date(&card.created_at),
                "updatedAt": iso_date(&card.updated_at),
                "staffTask": task_of(card),
                "_count": { "events": comments.get(&card.id).copied().unwrap_or(0) },
            })
        })
        .collect())
}

/// A member of the staff a card can be given to.
pub fn assignee(member: &staff_member::Model) -> Value {
    json!({
        "id": member.id,
        "userId": member.user_id,
        "username": member.username,
        "displayName": member.display_name,
        "avatarUrl": member.avatar_url,
    })
}

/// A card named elsewhere, in a link or among what a search found.
pub struct Reference {
    pub id: String,
    list_id: String,
    /// `BOUT-12`: the key of its list and its number there.
    pub key: String,
    title: String,
    kind: String,
    is_done: bool,
}

impl Reference {
    pub fn shown(&self) -> Value {
        json!({
            "id": self.id,
            "listId": self.list_id,
            "key": self.key,
            "title": self.title,
            "type": self.kind,
            "done": self.is_done,
        })
    }
}

/// The references of `cards`, in their order.
pub async fn references<C: ConnectionTrait>(
    db: &C,
    cards: Vec<card::Model>,
) -> Result<Vec<Reference>, DbErr> {
    if cards.is_empty() {
        return Ok(Vec::new());
    }
    let keys: HashMap<String, String> = list::Entity::find()
        .select_only()
        .columns([list::Column::Id, list::Column::Key])
        .filter(list::Column::Id.is_in(cards.iter().map(|card| card.list_id.as_str())))
        .into_tuple::<(String, String)>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    let done_steps: HashSet<String> = step::Entity::find()
        .select_only()
        .column(step::Column::Id)
        .filter(step::Column::Id.is_in(cards.iter().map(|card| card.column_id.as_str())))
        .filter(step::Column::IsDone.eq(true))
        .into_tuple::<String>()
        .all(db)
        .await?
        .into_iter()
        .collect();
    Ok(cards
        .into_iter()
        .map(|card| Reference {
            key: format!(
                "{}-{}",
                keys.get(&card.list_id).map_or("?", String::as_str),
                card.number
            ),
            is_done: done_steps.contains(&card.column_id),
            id: card.id,
            list_id: card.list_id,
            title: card.title,
            kind: card.kind,
        })
        .collect())
}

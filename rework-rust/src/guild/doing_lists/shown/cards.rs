//! A card, who it is given to and how many comments it got.
use runique::sea_orm::{JoinType, RelationDef};
use runique::{
    prelude::{serde_json::Value, *},
    utils::aliases::ADb,
};

use super::COMMENT;
use base_writing::format::iso_date;
use entities_team::{
    doing_list_event as event, doing_list_item as card, staff_member, staff_task as task,
    staff_task::TaskStatus,
};

/// A card, with the task that holds who it is given to.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownCard<'a> {
    pub id: &'a str,
    pub list_id: &'a str,
    pub guild_id: &'a str,
    pub column_id: &'a str,
    pub title: &'a str,
    pub position: i32,
    pub number: i32,
    #[serde(rename = "type")]
    pub kind: &'a str,
    pub estimate: Option<i32>,
    pub parent_id: Option<&'a str>,
    pub description: Option<&'a str>,
    pub priority: Option<&'a str>,
    pub due_date: Option<String>,
    pub labels: &'a [String],
    pub checklist: &'a Value,
    pub source_module: Option<&'a str>,
    pub source_id: Option<&'a str>,
    pub staff_task_id: Option<&'a str>,
    pub created_by_id: &'a str,
    pub created_at: String,
    pub updated_at: String,
    pub staff_task: Option<ShownTask<'a>>,
    #[serde(rename = "_count")]
    pub count: CardCount,
}

#[derive(Serialize)]
pub struct ShownTask<'a> {
    pub id: &'a str,
    pub status: &'a str,
    pub assignee: &'a Assignee,
}

#[derive(Serialize)]
pub struct CardCount {
    /// The comments alone.
    pub events: i64,
}

/// What some cards are shown with: their tasks of the planning and how many
/// comments each got.
pub struct Around {
    tasks: HashMap<String, (TaskStatus, Assignee)>,
    comments: HashMap<String, i64>,
}

impl Around {
    pub async fn of(db: &ADb, cards: &[card::Model]) -> Result<Self, DbErr> {
        if cards.is_empty() {
            return Ok(Self {
                tasks: HashMap::new(),
                comments: HashMap::new(),
            });
        }
        let task_ids: Vec<&str> = cards
            .iter()
            .filter_map(|card| card.staff_task_id.as_deref())
            .collect();
        let card_ids: Vec<&str> = cards.iter().map(|card| card.id.as_str()).collect();
        let comments = search!(event::Entity => ItemId in (card_ids), Kind eq COMMENT)
            .into_select()
            .select_only()
            .column(event::Column::ItemId)
            .column_as(event::Column::Id.count(), "comments")
            .group_by(event::Column::ItemId)
            .into_tuple::<(String, i64)>()
            .all(db);
        let (tasks, comments) = tokio::try_join!(given_tasks(db, task_ids), comments)?;
        Ok(Self {
            tasks,
            comments: comments.into_iter().collect(),
        })
    }

    /// `card`, one of those these were read for.
    pub fn shown<'a>(&'a self, card: &'a card::Model) -> ShownCard<'a> {
        let task_id = card.staff_task_id.as_deref();
        let task = task_id.and_then(|id| Some((id, self.tasks.get(id)?)));
        ShownCard {
            id: &card.id,
            list_id: &card.list_id,
            guild_id: &card.guild_id,
            column_id: &card.column_id,
            title: &card.title,
            position: card.position,
            number: card.number,
            kind: &card.kind,
            estimate: card.estimate,
            parent_id: card.parent_id.as_deref(),
            description: card.description.as_deref(),
            priority: card.priority.as_deref(),
            due_date: card.due_date.as_ref().map(iso_date),
            labels: card.labels.as_deref().unwrap_or_default(),
            checklist: &card.checklist,
            source_module: card.source_module.as_deref(),
            source_id: card.source_id.as_deref(),
            staff_task_id: task_id,
            created_by_id: &card.created_by_id,
            created_at: iso_date(&card.created_at),
            updated_at: iso_date(&card.updated_at),
            staff_task: task.map(|(id, (status, assignee))| ShownTask {
                id,
                status: status.db_value(),
                assignee,
            }),
            count: CardCount {
                events: self.comments.get(&card.id).copied().unwrap_or(0),
            },
        }
    }
}

/// The tasks `task_ids` by identifier, how far each is and who it is given to.
async fn given_tasks(
    db: &ADb,
    task_ids: Vec<&str>,
) -> Result<HashMap<String, (TaskStatus, Assignee)>, DbErr> {
    if task_ids.is_empty() {
        return Ok(HashMap::new());
    }
    let to_assignee: RelationDef = task::Entity::belongs_to(staff_member::Entity)
        .from(task::Column::AssigneeId)
        .to(staff_member::Column::Id)
        .into();
    let tasks: Vec<(String, TaskStatus, String, String, Name, Name, Name)> =
        search!(task::Entity => Id in (task_ids))
            .into_select()
            .select_only()
            .columns([task::Column::Id, task::Column::Status])
            .columns(ASSIGNEE)
            .join(JoinType::InnerJoin, to_assignee)
            .into_tuple()
            .all(db)
            .await?;
    let tasks = tasks.into_iter();
    Ok(tasks
        .map(|(task_id, status, id, user_id, username, name, picture)| {
            let assignee = Assignee::of((id, user_id, username, name, picture));
            (task_id, (status, assignee))
        })
        .collect())
}

type Name = Option<String>;

/// The columns an `Assignee` is read from, in the order of `Assignee::of`.
pub const ASSIGNEE: [staff_member::Column; 5] = [
    staff_member::Column::Id,
    staff_member::Column::UserId,
    staff_member::Column::Username,
    staff_member::Column::DisplayName,
    staff_member::Column::AvatarUrl,
];

/// A member of the staff a card can be given to.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Assignee {
    pub id: String,
    pub user_id: String,
    pub username: Name,
    pub display_name: Name,
    pub avatar_url: Name,
}

impl Assignee {
    pub fn of(read: (String, String, Name, Name, Name)) -> Self {
        let (id, user_id, username, display_name, avatar_url) = read;
        Self {
            id,
            user_id,
            username,
            display_name,
            avatar_url,
        }
    }
}

//! What of the planning the reminders are about, read for all of them at once.
use runique::prelude::*;

use base_writing::sent_values::Filled;
use entities_team::{
    staff_call as call, staff_meeting as meeting, staff_reminder as reminder, staff_task as task,
};

#[derive(Clone, Copy, PartialEq, Eq)]
pub enum LinkedKind {
    Task,
    Call,
    Meeting,
}

pub struct Linked<'a> {
    pub kind: LinkedKind,
    pub title: &'a str,
    pub description: Option<&'a str>,
}

/// A title and a description, by identifier.
type Items = HashMap<String, (String, Option<String>)>;

pub struct LinkedItems {
    tasks: Items,
    calls: Items,
    meetings: Items,
}

impl LinkedItems {
    pub async fn of(db: &ADb, reminders: &[reminder::Model]) -> Result<Self, DbErr> {
        let ids = |id: fn(&reminder::Model) -> Option<&str>| -> Vec<&str> {
            reminders.iter().filter_map(id).collect()
        };
        let tasks = read::<task::Entity>(
            db,
            ids(|reminder| reminder.task_id.as_deref()),
            [
                task::Column::Id,
                task::Column::Title,
                task::Column::Description,
            ],
        );
        let calls = read::<call::Entity>(
            db,
            ids(|reminder| reminder.call_id.as_deref()),
            [
                call::Column::Id,
                call::Column::Title,
                call::Column::Description,
            ],
        );
        let meetings = read::<meeting::Entity>(
            db,
            ids(|reminder| reminder.meeting_id.as_deref()),
            [
                meeting::Column::Id,
                meeting::Column::Title,
                meeting::Column::Description,
            ],
        );
        let (tasks, calls, meetings) = tokio::try_join!(tasks, calls, meetings)?;
        Ok(Self {
            tasks,
            calls,
            meetings,
        })
    }

    pub fn about(&self, reminder: &reminder::Model) -> Option<Linked<'_>> {
        let kinds = [
            (LinkedKind::Task, &self.tasks, &reminder.task_id),
            (LinkedKind::Call, &self.calls, &reminder.call_id),
            (LinkedKind::Meeting, &self.meetings, &reminder.meeting_id),
        ];
        kinds.into_iter().find_map(|(kind, items, id)| {
            let (title, description) = items.get(id.as_ref()?)?;
            Some(Linked {
                kind,
                title,
                description: description.filled(),
            })
        })
    }
}

/// The `columns` are the identifier, the title and the description.
async fn read<E: EntityTrait>(
    db: &ADb,
    ids: Vec<&str>,
    columns: [E::Column; 3],
) -> Result<Items, DbErr> {
    if ids.is_empty() {
        return Ok(Items::new());
    }
    let [id, ..] = columns;
    let rows = E::find()
        .select_only()
        .columns(columns)
        .filter(id.is_in(ids))
        .into_tuple::<(String, String, Option<String>)>()
        .all(db)
        .await?;
    let items = rows
        .into_iter()
        .map(|(id, title, description)| (id, (title, description)));
    Ok(items.collect())
}

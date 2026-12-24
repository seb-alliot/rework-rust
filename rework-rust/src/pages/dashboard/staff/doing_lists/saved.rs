//! What the bot answers about the doing lists, as `DoingLists.svelte` reads it.
use runique::prelude::serde_json::Value as Json;
use runique::prelude::*;

/// `GET …/doing-lists`.
#[derive(Deserialize)]
pub struct ListsAnswer {
    #[serde(default)]
    pub lists: Vec<List>,
}

#[derive(Deserialize)]
pub struct List {
    pub id: String,
    pub name: String,
    pub key: String,
    pub description: Option<String>,
    #[serde(default)]
    pub modules: Vec<String>,
    #[serde(default)]
    pub counts: Counts,
}

/// How many cards a list holds, and how many of them are in a final step.
#[derive(Default, Deserialize)]
pub struct Counts {
    pub total: i64,
    pub done: i64,
}

/// `GET …/doing-lists/{id}`.
#[derive(Deserialize)]
pub struct BoardAnswer {
    pub list: List,
    #[serde(default)]
    pub columns: Vec<Step>,
    #[serde(default)]
    pub items: Vec<Card>,
    #[serde(default)]
    pub links: Vec<Link>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Step {
    pub id: String,
    pub name: String,
    pub position: i64,
    pub wip_limit: Option<i64>,
    #[serde(default)]
    pub is_done: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Card {
    pub id: String,
    pub column_id: String,
    pub title: String,
    pub position: i64,
    pub number: i64,
    #[serde(rename = "type")]
    pub kind: String,
    pub estimate: Option<i64>,
    pub parent_id: Option<String>,
    pub description: Option<String>,
    pub priority: Option<String>,
    pub due_date: Option<DateTime<Utc>>,
    #[serde(default)]
    pub labels: Vec<String>,
    pub checklist: Option<Vec<Check>>,
    pub source_module: Option<String>,
    pub source_id: Option<String>,
    pub staff_task: Option<Task>,
    #[serde(rename = "_count", default)]
    pub thread: Thread,
}

impl Card {
    pub fn checklist(&self) -> &[Check] {
        self.checklist.as_deref().unwrap_or_default()
    }

    /// Who the card is given to.
    pub fn assignee(&self) -> Option<&Assignee> {
        self.staff_task.as_ref()?.assignee.as_ref()
    }
}

/// A point of a card's checklist.
#[derive(Deserialize, Serialize)]
pub struct Check {
    #[serde(default)]
    pub id: String,
    #[serde(default)]
    pub text: String,
    #[serde(default)]
    pub done: bool,
}

/// The task of the planning that holds who a card is given to.
#[derive(Deserialize)]
pub struct Task {
    pub assignee: Option<Assignee>,
}

/// How many comments a card got.
#[derive(Default, Deserialize)]
pub struct Thread {
    #[serde(rename = "events")]
    pub comments: i64,
}

/// A member of the staff a card can be given to.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Assignee {
    pub id: String,
    pub user_id: String,
    pub username: Option<String>,
    pub display_name: Option<String>,
    pub avatar_url: Option<String>,
}

impl Assignee {
    /// Their name on the server, their username, or their id.
    pub fn name(&self) -> &str {
        [&self.display_name, &self.username]
            .into_iter()
            .find_map(|name| name.as_deref().filter(|name| !name.is_empty()))
            .unwrap_or(&self.user_id)
    }
}

/// A link between two cards: `from` blocks, relates to or duplicates `to`.
#[derive(Deserialize)]
pub struct Link {
    pub id: String,
    #[serde(rename = "type")]
    pub kind: String,
    pub from: Reference,
    pub to: Reference,
}

/// A card named in a link, which may be of another list.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Reference {
    pub id: String,
    pub list_id: String,
    pub key: String,
    pub title: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub done: bool,
}

/// `GET …/doing-lists/search`.
#[derive(Deserialize)]
pub struct SearchAnswer {
    #[serde(default)]
    pub items: Vec<Reference>,
}

/// `GET …/doing-lists/assignees`.
#[derive(Deserialize)]
pub struct AssigneesAnswer {
    #[serde(default)]
    pub members: Vec<Assignee>,
}

/// `GET …/doing-lists/{id}/items/{id}/events`.
#[derive(Deserialize)]
pub struct ThreadAnswer {
    #[serde(default)]
    pub events: Vec<Event>,
}

/// A line of a card's thread: a comment, or something that happened to it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Event {
    pub id: String,
    pub actor_id: String,
    pub actor_name: String,
    pub kind: String,
    pub body: Option<String>,
    pub data: Option<Json>,
    pub created_at: DateTime<Utc>,
    pub updated_at: DateTime<Utc>,
}

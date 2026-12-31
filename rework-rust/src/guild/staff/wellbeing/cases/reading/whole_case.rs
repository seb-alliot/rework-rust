//! A case with everything it holds, read and given back.
use runique::prelude::*;

use crate::cases::{
    case_record::{context, not_found},
    reading::shown_case::{
        ShownCase, ShownDocument, ShownEvent, ShownMessage, ShownNote, ShownTask,
    },
};
use base_web::response::Failure;
use entities_support::{
    wellbeing_case as case, wellbeing_case_attachment as attachment, wellbeing_case_event as event,
    wellbeing_case_note as note, wellbeing_case_task as task,
    wellbeing_reporter_message as message,
};

/// A case and what it holds, each list the oldest first, the texts still sealed.
pub struct WholeCase {
    pub case: case::Model,
    pub events: Vec<event::Model>,
    notes: Vec<note::Model>,
    attachments: Vec<attachment::Model>,
    tasks: Vec<task::Model>,
    messages: Vec<message::Model>,
}

impl WholeCase {
    /// The case `id`, whoever asks: the caller checks they may read it.
    pub async fn read(db: &ADb, id: &str) -> Result<Self, Failure> {
        let notes = search!(note::Entity => CaseId eq id, asc CreatedAt).all(db);
        let events = search!(event::Entity => CaseId eq id, asc CreatedAt).all(db);
        let attachments = search!(attachment::Entity => CaseId eq id, asc CreatedAt).all(db);
        let tasks = search!(task::Entity => CaseId eq id, asc CreatedAt).all(db);
        let messages = search!(message::Entity => CaseId eq id, asc CreatedAt).all(db);
        let case = search!(case::Entity => Id eq id).first(db);
        let (case, notes, events, attachments, tasks, messages) =
            tokio::try_join!(case, notes, events, attachments, tasks, messages)?;
        Ok(Self {
            case: case.ok_or_else(not_found)?,
            events,
            notes,
            attachments,
            tasks,
            messages,
        })
    }

    /// The same with its texts opened.
    pub fn shown(&self) -> ShownWholeCase<'_> {
        // The case and the exchange with who reported it are bound to the server,
        // the rest to the case.
        let (of_server, of_case) = (self.case.guild_id.as_str(), context(&self.case.id));
        ShownWholeCase {
            case: ShownCase::of(&self.case, of_server),
            events: self.events.iter().map(ShownEvent::from).collect(),
            notes: self
                .notes
                .iter()
                .map(|note| ShownNote::of(note, &of_case))
                .collect(),
            attachments: self
                .attachments
                .iter()
                .map(|document| ShownDocument::of(document, &of_case))
                .collect(),
            tasks: self
                .tasks
                .iter()
                .map(|task| ShownTask::of(task, &of_case))
                .collect(),
            reporter_messages: self
                .messages
                .iter()
                .map(|message| ShownMessage::of(message, of_server))
                .collect(),
        }
    }
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownWholeCase<'a> {
    #[serde(flatten)]
    case: ShownCase<'a>,
    events: Vec<ShownEvent<'a>>,
    notes: Vec<ShownNote<'a>>,
    attachments: Vec<ShownDocument<'a>>,
    tasks: Vec<ShownTask<'a>>,
    reporter_messages: Vec<ShownMessage<'a>>,
}

/// Answers with the case after a write. `added`: how many tasks a plan just put in it.
pub async fn case_answer(
    db: &ADb,
    id: &str,
    status: StatusCode,
    added: Option<usize>,
) -> Result<Response, Failure> {
    let case = WholeCase::read(db, id).await?;
    let item = case.shown();
    Ok((status, Json(CaseAnswer { item, added })).into_response())
}

#[derive(Serialize)]
struct CaseAnswer<'a> {
    item: ShownWholeCase<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    added: Option<usize>,
}

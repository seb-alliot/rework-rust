//! What the cell writes about a case, from `/dashboard/{guild_id}/wellbeing`. The bot, or
//! the route of `guild::wellbeing`, checks who writes, cuts and seals every text.
use runique::prelude::serde_json::{Map, Value, json};

use form_shared::page_form::{
    Sent::{Several, SeveralIfShown, Toggle, Words, WordsIfAny, WordsOrNull},
    page_form,
};

page_form!(
    /// A case opened: `POST /wellbeing/cases` of the bot.
    CaseOpening,
    "case_opening",
    &[
        ("subjectUserId", WordsIfAny),
        ("subjectName", Words),
        ("title", Words),
        ("category", Words),
        ("severity", Words),
        ("summary", Words),
        ("assigneeId", WordsIfAny),
        ("reviewAt", WordsIfAny),
        ("signalId", WordsIfAny),
        ("tagIds", Several),
    ],
);

page_form!(
    /// What changes of a case: only the fields sent do.
    CaseChange,
    "case_change",
    &[
        ("status", Words),
        ("closedReason", Words),
        ("severity", Words),
        ("stage", WordsOrNull),
        ("assigneeId", WordsOrNull),
        ("reviewAt", WordsOrNull),
        ("tagIds", SeveralIfShown),
        ("removed", WordsIfAny),
    ],
);

impl CaseChange {
    /// The tags as they are once the one picked is put on or taken off.
    pub fn completes(&self, body: &mut Map<String, Value>) {
        if let Some(removed) = body.remove("removed")
            && let Some(tags) = body.get_mut("tagIds").and_then(Value::as_array_mut)
        {
            tags.retain(|tag| *tag != removed);
        }
    }
}

page_form!(
    /// Who follows the case from another cell of the network; nobody when empty.
    NetworkReferent,
    "network_referent",
    &[("referent", Words)],
);

impl NetworkReferent {
    /// `{server}:{member}` in the field, two values for the bot.
    pub fn completes(&self, body: &mut Map<String, Value>) {
        let picked = body.remove("referent").unwrap_or_default();
        let picked = picked.as_str().and_then(|picked| picked.split_once(':'));
        match picked {
            Some((guild, user)) => {
                body.insert("userId".into(), json!(user));
                body.insert("guildId".into(), json!(guild));
            }
            None => {
                body.insert("userId".into(), Value::Null);
            }
        }
    }
}

page_form!(
    /// A note on a case, and the colleagues told of it.
    CaseNote,
    "case_note",
    &[("content", Words), ("notifyUserIds", Several)],
);

page_form!(
    /// A note corrected by its author, or one of a referent of the network.
    NoteText,
    "note_text",
    &[("content", Words)],
);

page_form!(
    /// A task done, or to do again.
    StepState,
    "step_state",
    &[("done", Toggle)],
);

page_form!(
    /// The tasks of one of the plans of the cell.
    CasePlan,
    "case_plan",
    &[("planId", Words)],
);

page_form!(
    /// A link to a document of Google Drive.
    CaseDocument,
    "case_document",
    &[("label", Words), ("url", Words)],
);

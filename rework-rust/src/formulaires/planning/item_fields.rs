//! `POST /dashboard/{guild_id}/planning/tasks/{item_id}/fields` and
//! `…/{kind}/{item_id}/title`: a field changed where it is shown, sent alone.
use form_shared::page_form::{
    Sent::{WordsIfAny, WordsOrNull},
    page_form,
};

page_form!(
    /// `dueDate` is written on the server's clock.
    ItemFields,
    "item_fields",
    &[
        ("title", WordsIfAny),
        ("description", WordsOrNull),
        ("dueDate", WordsOrNull),
        ("priority", WordsIfAny),
        ("assigneeId", WordsIfAny),
    ],
);

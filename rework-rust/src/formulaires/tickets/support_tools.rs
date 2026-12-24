//! What the support keeps ready, and who may not open a ticket:
//! `/dashboard/{guild_id}/tickets/macros` and `/dashboard/{guild_id}/tickets/blacklist`.
use runique::prelude::serde_json::{Map, Value, json};

use crate::formulaires::shared::page_form::{
    Sent::{Number, NumberIfAny, Several, Toggle, Words, WordsOrNull},
    page_form,
};

page_form!(
    /// An answer sent in one click, new or changed: `guild::tickets::macros`.
    SavedMacro,
    "saved_macro",
    &[
        ("name", Words),
        ("category", WordsOrNull),
        ("emoji", WordsOrNull),
        ("content", Words),
        ("enabled", Toggle),
        ("position", Number),
        ("ticketTypeIds", Several),
        ("allowedRoleIds", Several),
        ("keywords", Words),
        ("autoSendOnOpen", Toggle),
        ("setTicketTypeId", WordsOrNull),
        ("addRoleId", WordsOrNull),
        ("removeRoleId", WordsOrNull),
        ("requestSatisfaction", Toggle),
        ("closeTicket", Toggle),
    ],
);

impl SavedMacro {
    /// The keywords, separated by commas in their field, as the route reads them.
    pub fn completes(&self, body: &mut Map<String, Value>) {
        let written = body.get("keywords").and_then(Value::as_str);
        let words = written.unwrap_or_default().split(',').map(str::trim);
        let words: Vec<_> = words.filter(|word| !word.is_empty()).collect();
        let words = json!(words);
        body.insert("keywords".into(), words);
    }
}

page_form!(
    /// What the member signs their answers with: `guild::tickets::signature`.
    OwnSignature,
    "own_signature",
    &[("content", Words), ("sendAsMe", Toggle)],
);

page_form!(
    /// A member who may not open a ticket any more: `guild::tickets::blacklist`.
    NewBan,
    "ticket_ban",
    &[
        ("userId", Words),
        ("duration", Words),
        ("customDays", NumberIfAny),
        ("reason", WordsOrNull),
        ("allowReopen", Toggle),
    ],
);

impl NewBan {
    /// How long it lasts, in days: `null` for ever.
    pub fn completes(&self, body: &mut Map<String, Value>) {
        let custom = body.remove("customDays").unwrap_or_default();
        let picked = body.remove("duration").unwrap_or_default();
        let days = match picked.as_str() {
            Some("day") => json!(1),
            Some("week") => json!(7),
            Some("month") => json!(30),
            Some("custom") => custom,
            _ => Value::Null,
        };
        body.insert("durationDays".into(), days);
    }
}

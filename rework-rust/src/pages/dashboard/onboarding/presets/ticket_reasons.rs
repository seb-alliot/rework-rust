//! What the members write to the staff for: each is a button of the panel of tickets.
use runique::prelude::serde_json::{Value, json};

use crate::server_language::ServerLanguage;

/// Its texts are `bot_ticket_<key>` and `bot_ticket_<key>_desc`.
pub struct TicketReason {
    pub key: &'static str,
    pub emoji: &'static str,
    /// The purposes of a server for which it is ticked at first.
    pub themes: &'static str,
}

pub static TICKET_REASONS: [TicketReason; 7] = [
    TicketReason {
        key: "question",
        emoji: "❓",
        themes: "communaute gaming entraide creation",
    },
    TicketReason {
        key: "help",
        emoji: "🆘",
        themes: "entraide",
    },
    TicketReason {
        key: "report",
        emoji: "⚠️",
        themes: "communaute gaming entraide creation",
    },
    TicketReason {
        key: "bug",
        emoji: "🐛",
        themes: "entraide gaming",
    },
    TicketReason {
        key: "apply",
        emoji: "📝",
        themes: "communaute gaming",
    },
    TicketReason {
        key: "partner",
        emoji: "🤝",
        themes: "communaute creation",
    },
    TicketReason {
        key: "feedback",
        emoji: "💡",
        themes: "creation",
    },
];

impl TicketReason {
    pub fn label(&self, language: ServerLanguage) -> String {
        language.text(&format!("bot_ticket_{}", self.key))
    }

    pub fn description(&self, language: ServerLanguage) -> String {
        language.text(&format!("bot_ticket_{}_desc", self.key))
    }

    /// As the settings of the tickets keep it.
    fn as_type(&self, language: ServerLanguage) -> Value {
        json!({
            "id": self.key,
            "label": self.label(language),
            "description": self.description(language),
            "emoji": self.emoji,
        })
    }
}

/// The types of tickets the server has: those of the panel it had before Kotbo, or of an
/// earlier visit.
pub fn kept_types(config: &Value) -> Vec<Value> {
    let types = config["ticketTypes"].as_array().into_iter().flatten();
    types
        .filter(|kind| kind["id"].is_string())
        .cloned()
        .collect()
}

/// Those of `kept`, as they are, then the ones `picked` that aren't among them.
pub fn types_with(kept: Vec<Value>, picked: &[String], language: ServerLanguage) -> Vec<Value> {
    let added: Vec<Value> = TICKET_REASONS
        .iter()
        .filter(|reason| picked.iter().any(|key| key == reason.key))
        .filter(|reason| kept.iter().all(|kind| kind["id"] != reason.key))
        .map(|reason| reason.as_type(language))
        .collect();
    kept.into_iter().chain(added).collect()
}

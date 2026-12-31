//! The ticket panel of another bot, read in its buttons: the only part of its tickets it
//! shows. The questions asked on opening one are in its own database.
use runique::{
    prelude::serde_json::Value,
    translation::{t, tf},
};

use super::{
    Reading,
    wording::{clean, text_of},
};
use crate::{
    findings::{Entity, Finding, Payload, TicketPanel, TicketSubject},
    patterns::TICKET_WORDS,
};
use base_discord::{requests::messages::Posted, server_content::server::Channel};
use base_writing::{format::slug, sent_values::cut_text};

/// The kinds of components, as Discord numbers them.
const BUTTON: u64 = 2;
const MENU: u64 = 3;

const BUTTONS: &str = "BUTTONS";
const DROPDOWN: &str = "DROPDOWN";

const USUAL_EMOJI: &str = "🎫";
const USUAL_TITLE: &str = "Support";
const MOST_SUBJECTS: usize = 10;
const LONGEST_LABEL: usize = 80;
const LONGEST_HINT: usize = 100;
const LONGEST_TITLE: usize = 100;
const LONGEST_TEXT: usize = 900;

pub fn inspect(reading: &Reading<'_>, channel: &Channel, history: &[Posted]) -> Option<Finding> {
    let mut messages = history.iter().rev();
    messages.find_map(|message| {
        let offered = reading
            .is_of_other_bot(message)
            .then(|| offered_in(&message.components))?;
        (!offered.subjects.is_empty()).then(|| describe(reading, channel, message, offered))
    })
}

/// What the buttons or the menu of a message offer.
struct Offered {
    kind: &'static str,
    /// The text of the first button.
    button: String,
    /// Each identifier once, the last one winning.
    subjects: Vec<TicketSubject>,
}

fn offered_in(rows: &[Value]) -> Offered {
    let mut offered = Offered {
        kind: BUTTONS,
        button: String::new(),
        subjects: Vec::new(),
    };
    let components = rows.iter().filter_map(|row| row["components"].as_array());
    // Counted with those read twice: a subject without a usable name is numbered.
    let mut read = 0;
    for component in components.flatten() {
        match component["type"].as_u64() {
            Some(BUTTON) => {
                let label = text_of(component, "label");
                if !TICKET_WORDS.is_match(label) {
                    continue;
                }
                read += 1;
                let subject = subject(label, label, "", &component["emoji"], read);
                if offered.button.is_empty() {
                    offered.button.clone_from(&subject.label);
                }
                offered.add(subject);
            }
            Some(MENU) => {
                offered.kind = DROPDOWN;
                for option in component["options"].as_array().into_iter().flatten() {
                    read += 1;
                    let label = text_of(option, "label");
                    let value = Some(text_of(option, "value")).filter(|value| !value.is_empty());
                    let hint = text_of(option, "description");
                    let named = value.unwrap_or(label);
                    offered.add(subject(named, label, hint, &option["emoji"], read));
                }
            }
            _ => {}
        }
    }
    offered.subjects.truncate(MOST_SUBJECTS);
    offered
}

impl Offered {
    fn add(&mut self, subject: TicketSubject) {
        let mut known = self.subjects.iter_mut();
        match known.find(|known| known.id == subject.id) {
            Some(known) => *known = subject,
            None => self.subjects.push(subject),
        }
    }
}

fn subject(named: &str, label: &str, hint: &str, emoji: &Value, number: usize) -> TicketSubject {
    let id = slug(&clean(named, usize::MAX), usize::MAX);
    TicketSubject {
        id: if id.is_empty() {
            format!("sujet-{number}")
        } else {
            id
        },
        label: clean(label, LONGEST_LABEL),
        description: clean(hint, LONGEST_HINT),
        // That of a server is too long to be kept.
        emoji: emoji["name"]
            .as_str()
            .filter(|_| emoji["id"].is_null())
            .unwrap_or(USUAL_EMOJI)
            .to_string(),
    }
}

fn describe(
    reading: &Reading<'_>,
    channel: &Channel,
    message: &Posted,
    offered: Offered,
) -> Finding {
    let embed = message.embeds.first().unwrap_or(&Value::Null);
    let or_usual = |text: String, usual: &str| {
        if text.is_empty() {
            reading.usual(usual)
        } else {
            text
        }
    };
    let title = clean(text_of(embed, "title"), LONGEST_TITLE);
    let description = embed["description"].as_str().unwrap_or(&message.content);
    let description = reading.as_template(description);
    let description = cut_text(&description, LONGEST_TEXT).to_string();

    // « Open a ticket » alone names no subject.
    let is_single = offered.kind == BUTTONS && offered.subjects.len() < 2;
    let count = offered.subjects.len();
    let told = [channel.name.as_str(), &message.author.username];
    let (said, detail, action) = if is_single {
        (
            t("api.migration_panel_title").into_owned(),
            "api.migration_panel_detail",
            t("api.migration_panel_action").into_owned(),
        )
    } else {
        let detail = if offered.kind == DROPDOWN {
            "api.migration_panel_menu_detail"
        } else {
            "api.migration_panel_buttons_detail"
        };
        (
            tf("api.migration_panel_subjects_title", &[count]),
            detail,
            tf("api.migration_panel_subjects_action", &[count]),
        )
    };
    let color = embed["color"].as_u64();
    let panel = TicketPanel {
        channel_id: channel.id.clone(),
        title: if title.is_empty() {
            USUAL_TITLE.to_string()
        } else {
            title
        },
        description: or_usual(description, "api.migration_panel_usual_text"),
        button_text: or_usual(offered.button, "api.migration_open_ticket"),
        color: color.map(|color| format!("#{color:06X}")),
        embed_type: offered.kind,
        types: if is_single {
            Vec::new()
        } else {
            offered.subjects
        },
    };
    Finding {
        key: "tickets.panel".to_string(),
        feature: "tickets",
        title: said,
        detail: tf(detail, &told),
        action: Some(action),
        entities: vec![Entity::from(channel)],
        payload: Some(Payload::TicketPanel(panel)),
        work: None,
    }
}

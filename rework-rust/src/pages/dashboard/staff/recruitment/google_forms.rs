//! The forms of Google whose answers come in as candidatures.
use runique::prelude::serde_json::{Value as Json, json};
use runique::prelude::*;

use super::saved::{FormsAnswer, GoogleForm};
use crate::{
    pages::dashboard::shared::translated_texts::{number, text, text_with},
    settings::SETTINGS,
};

/// The questions every new form starts with: their id, their kind and their
/// texts.
const FIRST_QUESTIONS: [(&str, &str, &str, &str); 4] = [
    (
        "discord_id",
        "short_text",
        "recruit_form_default_discord_id_label",
        "recruit_form_default_discord_id_desc",
    ),
    (
        "discord_username",
        "short_text",
        "recruit_form_default_username_label",
        "recruit_form_default_username_desc",
    ),
    (
        "email",
        "email",
        "recruit_form_default_email_label",
        "recruit_form_default_email_desc",
    ),
    (
        "age",
        "number",
        "recruit_form_default_age_label",
        "recruit_form_default_age_desc",
    ),
];

/// As `components/recruitment/google_forms.html` takes them.
#[derive(Serialize)]
pub struct GoogleForms {
    cards: Vec<Card>,
    /// `fields` of the structure a new form is created with, as JSON.
    first_questions: String,
}

#[derive(Serialize)]
struct Card {
    id: String,
    name: String,
    description: Option<String>,
    is_active: bool,
    /// The key as it may be shown; a form without one is answered at its link.
    key: Option<String>,
    link: String,
    received: String,
    new_key: String,
    script: String,
    delete: String,
}

impl GoogleForms {
    /// `api`: where the forms are written.
    pub fn of(answer: &FormsAnswer, api: &str) -> Self {
        let questions: Vec<Json> = FIRST_QUESTIONS
            .iter()
            .map(|(id, kind, label, description)| {
                json!({
                    "id": id,
                    "type": kind,
                    "label": text(label),
                    "description": text(description),
                    "required": true,
                })
            })
            .collect();
        let card = |form: GoogleForm| {
            let address = format!("{api}/{}", form.id);
            Card {
                received: text_with(
                    "recruit_applications_received",
                    &[("count", &number(form.received()))],
                ),
                link: format!("{}/form/{}", SETTINGS.dashboard_url, form.id),
                id: form.id,
                name: form.name,
                description: form.description.filter(|written| !written.is_empty()),
                is_active: form.is_active == Some(true),
                key: form.api_key.map(|key| key.display_key),
                new_key: format!("POST {address}/regenerate-key"),
                script: format!("{address}/script"),
                delete: format!("DELETE {address}"),
            }
        };
        Self {
            cards: answer
                .forms
                .iter()
                .filter_map(GoogleForm::read)
                .map(card)
                .collect(),
            first_questions: Json::Array(questions).to_string(),
        }
    }
}

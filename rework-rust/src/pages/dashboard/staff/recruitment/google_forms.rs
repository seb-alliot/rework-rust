//! The forms of Google whose answers come in as candidatures.
use runique::prelude::serde_json::{Value as Json, json};
use runique::prelude::*;

use super::saved::{FormsAnswer, GoogleForm};
use base::settings::SETTINGS;
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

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
}

/// A key just made: the server keeps nothing it could be read again from.
#[derive(Serialize)]
pub struct MadeKey {
    form: String,
    key: String,
}

impl MadeKey {
    /// `made`: what the route that made it answers.
    pub fn of(form: &str, made: &Json) -> Option<Self> {
        let key = made.get("apiKey")?.as_str()?;
        Some(Self {
            form: form.to_string(),
            key: key.to_string(),
        })
    }
}

/// `fields` of the structure a new form is created with.
pub fn first_questions() -> Json {
    let question = |(id, kind, label, description): &(&str, &str, &str, &str)| {
        json!({
            "id": id,
            "type": kind,
            "label": text(label),
            "description": text(description),
            "required": true,
        })
    };
    FIRST_QUESTIONS.iter().map(question).collect()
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
    /// Of the server `guild_id`. `here`: the address of the page.
    pub fn of(answer: &FormsAnswer, guild_id: &str, here: &str) -> Self {
        let card = |form: GoogleForm| {
            let address = format!("{here}/google-forms/{}", form.id);
            Card {
                received: text_with(
                    "recruit_applications_received",
                    &[("count", &number(form.received()))],
                ),
                link: format!("{}/form/{}", SETTINGS.dashboard_url, form.id),
                name: form.name,
                description: form.description.filter(|written| !written.is_empty()),
                is_active: form.is_active == Some(true),
                key: form.api_key.map(|key| key.display_key),
                new_key: format!("{address}/key"),
                script: format!(
                    "/api/dashboard/guilds/{guild_id}/recruitment/forms/{}/script",
                    form.id
                ),
                delete: format!("{address}/delete"),
                id: form.id,
            }
        };
        Self {
            cards: answer
                .forms
                .iter()
                .filter_map(GoogleForm::read)
                .map(card)
                .collect(),
        }
    }
}

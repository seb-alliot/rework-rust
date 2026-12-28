//! `POST /dashboard/{guild_id}/onboarding/rules`: the articles kept among those the
//! step offers, as the member wrote them again.
use runique::prelude::*;

use form_shared::settings_parts::{ON, field_text, toggle};

/// The articles offered, in their order: `<name>_on`, `<name>_title` and
/// `<name>_description` hold what is kept of each.
pub const RULES: [&str; 8] = [
    "respect",
    "spam",
    "pub",
    "nsfw",
    "channels",
    "privacy",
    "staff",
    "discord-tos",
];

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct ChosenRules {
    pub form: Forms,
}

/// An article kept.
pub struct ChosenRule<'a> {
    pub name: &'static str,
    pub title: &'a str,
    pub description: &'a str,
}

impl ChosenRules {
    pub const NAME: &'static str = "chosen_rules";

    pub fn kept(&self) -> Vec<ChosenRule<'_>> {
        let said = |name: &str, part: &str| field_text(&self.form, &format!("{name}_{part}"));
        RULES
            .into_iter()
            .filter(|name| said(name, "on") == ON)
            .map(|name| ChosenRule {
                name,
                title: said(name, "title"),
                description: said(name, "description"),
            })
            .collect()
    }
}

impl FormAccess for ChosenRules {
    impl_form_access!();

    fn register_fields(form: &mut Forms) {
        for name in RULES {
            toggle(form, &format!("{name}_on"));
            for part in ["title", "description"] {
                form.field(&TextField::plaintext(&format!("{name}_{part}")));
            }
        }
    }
}

impl RuniqueForm for ChosenRules {}

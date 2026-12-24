//! The languages, the ways to verify a member and the texts they give.
use runique::prelude::*;

use super::{CAPTCHA, bot_answers::Answer, planned_rows::Row};
use page_channels_management::choice_cards::Described;
use pages_core::dashboard::shared::{
    forms::shown_choices::ChoiceCard,
    writing::translated_texts::{text, text_with},
};

const LANGUAGES: [(&str, &str); 2] = [("fr", "home_botlanguage_fr"), ("en", "home_botlanguage_en")];

/// How the role of the members is given.
pub(super) const VERIFICATIONS: [Described; 2] = [
    (
        "arrival",
        "st_verification_autorole",
        &["st_verification_autorole_desc"],
    ),
    (
        CAPTCHA,
        "st_verification_captcha",
        &["st_verification_captcha_desc"],
    ),
];

/// What the bot speaks when nothing says it.
const USUAL_LANGUAGE: &str = "en";

#[derive(Serialize)]
pub(super) struct Language {
    note: String,
    choices: Vec<ChoiceCard>,
    /// The one in use, whose card says where it comes from.
    spoken: String,
    detected: String,
    is_automatic: bool,
}

#[derive(Serialize)]
pub(super) struct Verification {
    pub(super) hint: String,
    pub(super) without_role: String,
    pub(super) ways: Vec<ChoiceCard>,
    pub(super) captcha: Vec<Row>,
}

impl Language {
    pub(super) fn of(chosen: Option<&str>, detected: Option<&str>, answer: &Answer) -> Self {
        let spoken = chosen.or(detected).unwrap_or(USUAL_LANGUAGE);
        let detected = detected
            .and_then(|detected| LANGUAGES.into_iter().find(|(code, _)| *code == detected))
            .map(|(_, name)| text(name));
        Self {
            note: text(if answer.applied.is_some() {
                "home_botlanguage_hint"
            } else if answer.locale == "en" {
                "st_locale_notice_en"
            } else {
                "st_locale_notice"
            }),
            choices: LANGUAGES
                .into_iter()
                .map(|(code, name)| ChoiceCard {
                    value: code,
                    label: text(name),
                    hints: (code == spoken)
                        .then(|| {
                            text(if chosen.is_some() {
                                "home_botlanguage_mode_manual"
                            } else {
                                "home_botlanguage_mode_auto"
                            })
                        })
                        .into_iter()
                        .collect(),
                })
                .collect(),
            spoken: spoken.to_string(),
            detected: detected.map_or_else(
                || text("home_botlanguage_detected_none"),
                |name| text_with("home_botlanguage_detected", &[("lang", &name)]),
            ),
            is_automatic: chosen.is_none(),
        }
    }
}

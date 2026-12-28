//! The forms, the sanctions and the exchanges of the page of appeals.
use runique::prelude::*;

use super::{
    bot_answers::{LatestAppeal, Sanction, SavedForm, SavedMessage},
    page_content::ZONE,
};
use crate::questions::{Question, look_of, questions_of};
use tools::writing::{
    local_dates::{LocalDate, Written},
    translated_texts::text,
};

/// What a form puts at the head of the page, and the theme the script applies.
#[derive(Clone, Default, Serialize)]
pub struct Head {
    look: String,
    /// Empty without any, as the two others.
    banner: String,
    logo: String,
    welcome: String,
}

#[derive(Serialize)]
pub struct ShownForm {
    pub kind: String,
    /// The one shown when the page opens.
    pub is_first: bool,
    #[serde(flatten)]
    pub head: Head,
    pub confirmation: String,
    questions: Vec<Question>,
}

#[derive(Serialize)]
pub struct ShownSanction {
    id: String,
    kind: String,
    label: String,
    date: LocalDate,
    moderator: Option<String>,
    reason: String,
    is_picked: bool,
}

#[derive(Serialize)]
pub struct Message {
    is_staff: bool,
    content: String,
    at: Option<LocalDate>,
}

/// The exchanges with the staff. `with_answer`: what the member said is shown too, for an
/// appeal from before they were kept one by one.
pub fn messages_of(latest: &LatestAppeal, with_answer: bool) -> Vec<Message> {
    if let Some(messages) = latest.messages.as_ref().filter(|kept| !kept.is_empty()) {
        return messages.iter().map(Message::of).collect();
    }
    let said = |is_staff: bool, content: &Option<String>| {
        let content = content.clone().filter(|words| !words.is_empty())?;
        Some(Message {
            is_staff,
            content,
            at: None,
        })
    };
    let Some(asked) = said(true, &latest.info_request) else {
        return Vec::new();
    };
    let answer = with_answer
        .then(|| said(false, &latest.info_response))
        .flatten();
    [Some(asked), answer].into_iter().flatten().collect()
}

impl Message {
    fn of(saved: &SavedMessage) -> Self {
        let at = saved.created_at.as_ref();
        Self {
            is_staff: saved.author.as_deref() == Some("staff"),
            content: saved.content.clone(),
            at: at.map(|date| LocalDate::of(date, Written::Moment, &ZONE)),
        }
    }
}

impl ShownSanction {
    pub fn of(sanction: &Sanction, is_picked: bool) -> Self {
        Self {
            id: sanction.id.clone(),
            kind: sanction.kind.clone(),
            label: sanction.type_label.clone(),
            date: LocalDate::of(&sanction.created_at, Written::LongDay, &ZONE),
            moderator: sanction
                .moderator_tag
                .clone()
                .filter(|name| !name.is_empty()),
            reason: sanction.reason.clone().unwrap_or_default(),
            is_picked,
        }
    }
}

impl ShownForm {
    pub fn of(
        kind: &str,
        form: &SavedForm,
        icon: Option<&String>,
        welcome: Option<&String>,
    ) -> Self {
        let named = |name: &str| {
            let written = form.theme[name].as_str().filter(|words| !words.is_empty());
            written.map(str::to_string)
        };
        let mut questions = questions_of(&form.structure);
        questions.retain(|question| question.kind != "discord_connect");
        for question in &mut questions {
            question.ask_simply();
        }
        Self {
            kind: kind.to_string(),
            is_first: false,
            head: Head {
                look: look_of(&form.theme, &form.structure, form.custom_css.as_deref()),
                banner: named("bannerUrl").unwrap_or_default(),
                logo: named("logoUrl")
                    .or_else(|| icon.cloned())
                    .unwrap_or_default(),
                welcome: welcome
                    .filter(|words| !words.is_empty())
                    .cloned()
                    .or_else(|| named("welcomeText"))
                    .unwrap_or_default(),
            },
            confirmation: named("confirmationText").unwrap_or_else(|| text("pa_sent_desc")),
            questions,
        }
    }
}

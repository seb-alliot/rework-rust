//! The buttons of a panel, and the questions they ask.
use runique::prelude::{
    serde_json::{Value, from_value, json},
    *,
};

use super::{
    edited::{Edited, ForumTags, TARGETS, slow_mode},
    load,
    saved::{Button, Question},
};
use crate::{
    Asked, Tab,
    choice_cards::cards,
    rows::{RowState, Which},
    threads::auto_threads::{archives, options_with_picked},
};
use dashboard_frame::visit::member_visit::Visit;
use forms_channels_management::{BUTTON_LIMITS, ButtonLimits, SLOW_MODES};
use tools::{
    forms::{
        form_choices::{Choice, SelectOption, with_missing_choices},
        shown_choices::ChoiceCard,
    },
    page::page_links::link_to,
    writing::translated_texts::text,
};

const STYLES: [(&str, &str); 4] = [
    ("primary", "tp_style_primary"),
    ("secondary", "tp_style_secondary"),
    ("success", "tp_style_success"),
    ("danger", "tp_style_danger"),
];

/// A button, in a form of its own.
#[derive(Serialize)]
pub struct ButtonForm {
    state: RowState,
    settings: Button,
    questions: Vec<QuestionForm>,
    /// Where one more question comes from, and where they are changed.
    questions_at: String,
    styles: Vec<SelectOption>,
    targets: Vec<ChoiceCard>,
    archives: Vec<SelectOption>,
    slow_modes: Vec<SelectOption>,
    cooldown_minutes: i64,
    pub(super) tags: Vec<Choice>,
    has_forum: bool,
}

/// A question of a button, in a form of its own.
#[derive(Serialize)]
pub struct QuestionForm {
    state: RowState,
    /// The id of its button.
    pub(super) button: String,
    settings: Question,
}

impl ButtonForm {
    pub(super) fn of(state: RowState, settings: Button, tags: &[ForumTags]) -> Self {
        let questions_at = format!("{}/questions", state.address());
        let forum = tags
            .iter()
            .find(|forum| settings.target_channel_id.as_ref() == Some(&forum.id));
        let saved: Vec<_> = settings
            .forum_tag_ids
            .iter()
            .chain(&settings.forum_choice_tag_ids)
            .chain(&settings.resolved_tag_id)
            .cloned()
            .map(Some)
            .collect();
        Self {
            styles: options_with_picked(&STYLES, &settings.style),
            targets: cards(&TARGETS),
            archives: archives(settings.archive_minutes),
            slow_modes: SLOW_MODES
                .iter()
                .map(|seconds| SelectOption {
                    value: seconds.to_string(),
                    label: slow_mode(*seconds),
                    picked: *seconds == settings.slowmode_seconds,
                })
                .collect(),
            cooldown_minutes: (settings.cooldown_seconds as f64 / 60.0).round() as i64,
            has_forum: forum.is_some(),
            tags: with_missing_choices(
                forum.map(|forum| forum.tags.clone()).unwrap_or_default(),
                &saved.iter().collect::<Vec<_>>(),
                "",
            ),
            questions: QuestionForm::all(&settings.fields, &questions_at, state.key()),
            questions_at,
            state,
            settings,
        }
    }
}

impl QuestionForm {
    fn all(questions: &[Question], list: &str, button: &str) -> Vec<Self> {
        let questions = questions.iter().map(|question| Self {
            state: RowState::of(list, &question.id),
            button: button.to_string(),
            settings: question.clone(),
        });
        questions.collect()
    }
}

/// Where the buttons of the panel `id` are changed.
pub fn buttons_address(visit: &Visit, id: &str) -> String {
    let here = link_to(visit.guild_id(), &Tab::AutoThread.path());
    buttons_list(&here, id)
}

pub(super) fn buttons_list(here: &str, id: &str) -> String {
    format!("{here}/panels/{}/buttons", runique::urlencoding::encode(id))
}

/// The same for the questions of the button `id` of the list `buttons`.
pub fn questions_address(buttons: &str, id: &str) -> String {
    format!("{buttons}/{}/questions", runique::urlencoding::encode(id))
}

/// What a panel starts with, and what another one starts as.
pub fn usual_button() -> Value {
    json!({
        "label": text("tp_default_button"),
        "titleLabel": text("tp_default_title_label"),
    })
}

/// The button to draw.
pub enum Shown {
    /// The one that has this id, saved or not.
    Saved(String),
    /// The one sent, refused.
    Sent(Value, RowState),
}

/// A button of the panel `panel_id`, and what it is drawn with.
pub async fn one_button(
    visit: &Visit,
    panel_id: &str,
    shown: Shown,
) -> Option<(ButtonForm, Edited)> {
    let here = link_to(visit.guild_id(), &Tab::AutoThread.path());
    let asked = Asked {
        panel: Some(panel_id.to_string()),
        ..Asked::default()
    };
    let mut edited = load(visit, &here, &asked).await?.edited?;
    // Without this one, the first is opened.
    if edited.settings.id.as_deref() != Some(panel_id) {
        return None;
    }
    let button = match shown {
        Shown::Saved(id) => {
            let mut buttons = edited.buttons.iter();
            let at = buttons.position(|button| button.settings.id == id)?;
            edited.buttons.swap_remove(at)
        }
        Shown::Sent(row, state) => {
            let sent: Button = from_value(row).unwrap_or_default();
            ButtonForm::of(state, sent, &edited.tags)
        }
    };
    Some((button, edited))
}

/// One of the questions `rows`, or another, and what it is drawn with.
pub fn one_question(
    list: &str,
    button: String,
    which: Which,
    rows: &[Value],
) -> (QuestionForm, ButtonLimits) {
    let (state, row) = match which {
        Which::New => (RowState::added(list), None),
        Which::At(at) => {
            let row = rows.get(at);
            let id = row.and_then(|row| row["id"].as_str()).unwrap_or_default();
            (RowState::of(list, id), row.cloned())
        }
        Which::Sent(row, state) => (state, Some(row)),
    };
    let settings = row.and_then(|row| from_value(row).ok()).unwrap_or_default();
    let question = QuestionForm {
        state,
        button,
        settings,
    };
    (question, BUTTON_LIMITS)
}

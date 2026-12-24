//! `POST …/channels-management/auto-thread/panels/{panel_id}/buttons/{button_id}`: a
//! button of a panel, which opens a thread. By hand: the bot keeps the buttons with
//! their panel, whose message it writes again.
use runique::{
    prelude::{
        serde_json::{Value, json},
        *,
    },
    translation::t,
};

use super::panel_question::LONGEST_ANSWER;
use crate::channels_management::refuse_unknown_channel;
use base::common::writing::format::is_discord_id;
use form_shared::{once_each, refuse};

#[derive(Serialize, Debug, Clone)]
#[serde(transparent)]
pub struct PanelButton {
    pub form: Forms,
}

/// The limits of the bot (`packages/shared/src/threadPanel`).
#[derive(Serialize)]
pub struct ButtonLimits {
    label: u32,
    emoji: u32,
    /// The label of a question, the title being one.
    question: u32,
    example: u32,
    thread_name: u32,
    first_message: u32,
    open: i64,
    /// In minutes: seven days.
    cooldown: i64,
    claim_days: i64,
    roles: usize,
    tags: usize,
    offered_tags: usize,
    /// One less when it offers tags: the menu takes the place of a question.
    questions: usize,
    answer: i64,
}

pub const BUTTON_LIMITS: ButtonLimits = ButtonLimits {
    label: 80,
    emoji: 64,
    question: 45,
    example: 100,
    thread_name: 100,
    first_message: 2000,
    open: 50,
    cooldown: 10_080,
    claim_days: 365,
    roles: 25,
    tags: 5,
    offered_tags: 25,
    questions: 4,
    answer: LONGEST_ANSWER,
};

const LABEL: &str = "label";
const TARGET: &str = "target";
const PLACE: &str = "targetChannelId";
const COOLDOWN: &str = "cooldownMinutes";
const RESOLVED: &str = "resolvedTagId";
const JOINS: &str = "joinRequests";

/// Their longest.
const TEXTS: [(&str, u32); 6] = [
    (LABEL, BUTTON_LIMITS.label),
    ("emoji", BUTTON_LIMITS.emoji),
    ("titleLabel", BUTTON_LIMITS.question),
    ("titlePlaceholder", BUTTON_LIMITS.example),
    ("nameTemplate", BUTTON_LIMITS.thread_name),
    ("starterMessage", BUTTON_LIMITS.first_message),
];
const CHOICES: [(&str, &[&str]); 2] = [
    ("style", &["primary", "secondary", "success", "danger"]),
    (TARGET, &["public", "private", "forum"]),
];
/// In seconds, those Discord takes.
pub const SLOW_MODES: [i64; 14] = [
    0, 5, 10, 15, 30, 60, 120, 300, 600, 900, 1800, 3600, 7200, 21_600,
];
/// In minutes.
const ARCHIVES: [i64; 4] = [60, 1440, 4320, 10_080];
const DELAYS: [(&str, &[i64]); 2] = [
    ("archiveMinutes", &ARCHIVES),
    ("slowmodeSeconds", &SLOW_MODES),
];
/// Their most.
const NUMBERS: [(&str, i64); 3] = [
    ("maxOpenPerMember", BUTTON_LIMITS.open),
    (COOLDOWN, BUTTON_LIMITS.cooldown),
    ("claimAfterDays", BUTTON_LIMITS.claim_days),
];
/// How many ids at most.
const LISTS: [(&str, usize); 4] = [
    ("mentionRoleIds", BUTTON_LIMITS.roles),
    ("allowedRoleIds", BUTTON_LIMITS.roles),
    ("forumTagIds", BUTTON_LIMITS.tags),
    ("forumChoiceTagIds", BUTTON_LIMITS.offered_tags),
];

impl PanelButton {
    pub const NAME: &'static str = "panel_button";

    /// A browser sends its line breaks as `\r\n`.
    fn text(&self, name: &str) -> String {
        let text = self.cleaned::<String>(name).unwrap_or_default();
        text.replace("\r\n", "\n")
    }

    /// The button, as the bot keeps it. Its questions have forms of their own.
    pub fn body(&self) -> Value {
        let mut body = json!({
            PLACE: self.cleaned::<String>(PLACE),
            RESOLVED: self.cleaned::<String>(RESOLVED),
            JOINS: self.cleaned::<bool>(JOINS).unwrap_or_default(),
        });
        for (name, _) in TEXTS {
            body[name] = self.text(name).into();
        }
        for (name, _) in CHOICES {
            body[name] = self.text(name).into();
        }
        for (name, _) in DELAYS {
            body[name] = self.text(name).parse::<i64>().ok().into();
        }
        for (name, _) in NUMBERS {
            let number = self.cleaned::<i64>(name).unwrap_or_default();
            if name == COOLDOWN {
                body["cooldownSeconds"] = (number * 60).into();
            } else {
                body[name] = number.into();
            }
        }
        for (name, most) in LISTS {
            let ids = self.cleaned_enums::<String>(name);
            let mut ids = once_each(ids.into_iter().filter(|id| is_discord_id(id)));
            ids.truncate(most);
            body[name] = ids.into();
        }
        body
    }
}

impl FormAccess for PanelButton {
    impl_form_access!();

    // Drawn by the page, once for each button.
    fn register_fields(form: &mut Forms) {
        for (name, longest) in TEXTS {
            form.field(&TextField::plaintext(name).max_length(longest, ""));
        }
        if let Some(label) = form.field_mut(LABEL) {
            let why = t("dashboard.tp_err_button_label_required");
            label.set_required(true, Some(&why));
        }
        for (name, values) in CHOICES {
            let mut list = ChoiceField::new(name).required();
            for value in values {
                list = list.add_choice(value, "");
            }
            form.field(&list);
        }
        for (name, values) in DELAYS {
            let mut list = ChoiceField::new(name).required();
            for value in values {
                list = list.add_choice(&value.to_string(), "");
            }
            form.field(&list);
        }
        for (name, most) in NUMBERS {
            let number = NumericField::integer(name).min_i64(0, "").max_i64(most, "");
            form.field(&number);
        }
        form.field(&HiddenField::new(PLACE));
        form.field(&HiddenField::new(RESOLVED));
        for (name, _) in LISTS {
            form.field(&HiddenField::new(name));
        }
        form.field(&BooleanField::new(JOINS).checked_value("on"));
    }
}

#[async_trait]
impl RuniqueForm for PanelButton {
    async fn clean_field(&mut self, name: &str) -> bool {
        if name != PLACE {
            return true;
        }
        if self.text(TARGET) == "forum" && self.cleaned::<String>(PLACE).is_none() {
            return refuse(
                self.forms_mut(),
                PLACE,
                "dashboard.tp_err_forum_channel_required",
            );
        }
        refuse_unknown_channel(self, PLACE)
    }
}

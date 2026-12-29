//! The candidature that is open: who sent it, what they answered, and what
//! the member may decide about it.
use std::{borrow::Cow, collections::BTreeMap};

use runique::chrono_tz::Tz;
use runique::prelude::serde_json;
use runique::prelude::*;

use super::{
    candidates::status_badge,
    saved::{Candidature, Forms, Hierarchy, Tutor, filled},
};
use page_member_and_staff::staff_management::dates::{from_now, precisely};
use tools::{
    forms::{form_choices::Choice, menu_items::MenuItem},
    writing::translated_texts::{day, text, text_with},
};

/// The form of the page whose buttons are sent alone.
const DEEDS: &str = "rc-deeds";

#[derive(Serialize)]
pub struct Badge {
    pub label: String,
    pub tone: &'static str,
}

/// What deciding takes: the right to, and who a newcomer can be entrusted to.
pub struct Reviewing<'a> {
    /// The address of the page.
    pub here: &'a str,
    pub may_moderate: bool,
    pub tutors: Vec<Tutor>,
    pub hierarchies: Vec<Hierarchy>,
}

/// As `components/recruitment/file.html` takes it.
#[derive(Serialize)]
pub struct File<'a> {
    id: &'a str,
    name: Cow<'a, str>,
    initial: String,
    status: Badge,
    form: Option<&'a str>,
    sent: String,
    sent_on: String,
    discord_id: Option<&'a str>,
    /// The list without any candidature open.
    back: String,
    /// What is decided is sent under it.
    address: String,
    may_moderate: bool,
    menu: Vec<MenuItem>,
    menu_label: String,
    deciding: Option<Deciding>,
    auto_reject_reason: Option<&'a str>,
    rejection_reason: Option<&'a str>,
    oral_notes: Option<&'a str>,
    has_ticket: bool,
    reapply: Option<String>,
    answers: Vec<Written<'a>>,
    notes: &'a str,
    /// Sent back with the notes, as the bot asks.
    saved_status: &'a str,
}

#[derive(Serialize)]
struct Written<'a> {
    question: &'a str,
    answer: Cow<'a, str>,
}

/// The buttons of the candidature, by where it stands.
#[derive(Serialize)]
struct Deciding {
    /// `pending`, `auto_rejected` or `oral`.
    stands: &'static str,
    /// `Entretien oral (1/2)`.
    step: Option<String>,
    pass_label: String,
    /// The last step is passed in a dialog: the newcomer joins the staff.
    accepting: Option<Accepting>,
}

#[derive(Serialize)]
struct Accepting {
    tutors: Vec<Choice>,
    hierarchies: Vec<Choice>,
    /// The grades of each hierarchy, the lowest first, as JSON.
    grades: String,
}

impl<'a> File<'a> {
    pub fn of(
        read: &'a Candidature,
        forms: &'a Forms,
        zone: &Tz,
        reviewing: Reviewing,
        back: String,
    ) -> Self {
        let name = read.name();
        let sent_at = read.sent_at();
        let may_moderate = reviewing.may_moderate;
        let address = format!("{}/candidatures/{}", reviewing.here, read.id);
        let delete = MenuItem {
            label: text("recruit_delete_tooltip"),
            icon: "trash",
            sends: format!("{address}/delete"),
            form: DEEDS,
            tone: "danger",
            confirms: format!(
                "{}\n\n{}",
                text("recruit_confirm_delete_title"),
                text("recruit_confirm_delete_desc")
            ),
            ..MenuItem::default()
        };
        let is_refused = read.status == "REJECTED";
        let reapply = read.reapply_after.as_deref();
        let reapply = reapply.and_then(|date| date.parse::<DateTime<Utc>>().ok());
        Self {
            id: &read.id,
            initial: name
                .chars()
                .next()
                .map(|first| first.to_uppercase().collect::<String>())
                .unwrap_or_default(),
            menu_label: text_with("recruit_candidate_options", &[("name", &name)]),
            name,
            status: status_badge(&read.status),
            form: forms.name(read.form()),
            sent: sent_at
                .map(|date| from_now(&date, zone))
                .unwrap_or_default(),
            sent_on: sent_at
                .map(|date| precisely(&date, zone))
                .unwrap_or_default(),
            discord_id: filled(&read.discord_id),
            back,
            address,
            may_moderate,
            menu: if may_moderate {
                vec![delete]
            } else {
                Vec::new()
            },
            deciding: may_moderate
                .then(|| Deciding::of(read, forms, reviewing))
                .flatten(),
            auto_reject_reason: filled(&read.auto_reject_reason)
                .filter(|_| read.auto_rejected == Some(true)),
            rejection_reason: filled(&read.rejection_reason).filter(|_| is_refused),
            oral_notes: filled(&read.oral_notes),
            has_ticket: read.status == "ORAL" && filled(&read.ticket_channel_id).is_some(),
            reapply: reapply
                .filter(|date| *date > Utc::now())
                .map(|date| text_with("recruit_reapply_after", &[("date", &day(&date, zone))])),
            answers: read
                .answers(forms)
                .into_iter()
                .map(|(question, answer)| Written {
                    question: forms.question(question),
                    answer,
                })
                .collect(),
            notes: read.notes.as_deref().unwrap_or_default(),
            saved_status: &read.status,
        }
    }
}

impl Deciding {
    /// `None` once the candidature is settled.
    fn of(read: &Candidature, forms: &Forms, reviewing: Reviewing) -> Option<Self> {
        let waiting = |stands| Self {
            stands,
            step: None,
            pass_label: text("recruit_action_oral_pass"),
            accepting: None,
        };
        match read.status.as_str() {
            "PENDING" => Some(waiting("pending")),
            "AUTO_REJECTED" => Some(waiting("auto_rejected")),
            "ORAL" => {
                let steps = forms.steps(read.form());
                let last = steps.len().saturating_sub(1);
                let reached = usize::try_from(read.step_index.unwrap_or_default());
                let at = reached.unwrap_or_default().min(last);
                let is_last = at + 1 >= steps.len();
                Some(Self {
                    stands: "oral",
                    step: steps
                        .get(at)
                        .map(|name| format!("{name} ({}/{})", at + 1, steps.len())),
                    pass_label: text(if is_last {
                        "recruit_action_accept"
                    } else {
                        "recruit_action_oral_pass"
                    }),
                    accepting: is_last.then(|| Accepting::of(reviewing)),
                })
            }
            _ => None,
        }
    }
}

impl Accepting {
    fn of(reviewing: Reviewing) -> Self {
        let named = |tutor: Tutor| {
            let names = [&tutor.display_name, &tutor.username];
            let name = names.into_iter().flatten().find(|name| !name.is_empty());
            let name = name.map_or(tutor.user_id.as_str(), String::as_str);
            Choice {
                name: format!("{name} ({})", tutor.grade),
                id: tutor.user_id,
            }
        };
        let grades: BTreeMap<&str, Vec<&str>> = reviewing
            .hierarchies
            .iter()
            .map(|hierarchy| {
                let mut grades: Vec<_> = hierarchy.roles.iter().collect();
                grades.sort_by_key(|grade| grade.sort_order.unwrap_or_default());
                let names = grades.into_iter().map(|grade| grade.name.as_str());
                (hierarchy.id.as_str(), names.collect())
            })
            .collect();
        Self {
            grades: serde_json::to_string(&grades).unwrap_or_default(),
            tutors: reviewing.tutors.into_iter().map(named).collect(),
            hierarchies: reviewing
                .hierarchies
                .into_iter()
                .map(|hierarchy| Choice {
                    id: hierarchy.id,
                    name: hierarchy.name,
                })
                .collect(),
        }
    }
}

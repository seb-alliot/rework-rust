//! Those who signed up to an event, with what they wrote in its form.
use runique::chrono_tz::Tz;
use runique::prelude::serde_json::Value;
use runique::prelude::*;

use super::answer::{Registration, first_name};
use dashboard_frame::people::shown_members::{MemberFiles, ShownMember};
use tools::writing::translated_texts::{date_and_time, text, text_with};

/// As `event_registrations` of `components/events/registrations.html` takes
/// them.
#[derive(Serialize)]
pub struct Registrations {
    title: String,
    is_tournament: bool,
    has_form: bool,
    /// What is asked before taking someone off.
    removal: String,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    seed: String,
    team: String,
    member: ShownMember,
    /// The rest of their team.
    with: String,
    date: String,
    has_answers: bool,
    answers: Vec<Written>,
    removes: String,
}

/// An answer to a question of the form.
#[derive(Serialize)]
struct Written {
    question: String,
    answer: String,
}

/// What the event tells about itself to its registrations.
pub struct Asked<'a> {
    /// The page's own.
    pub address: &'a str,
    pub is_tournament: bool,
    pub has_form: bool,
    pub zone: &'a Tz,
}

impl Registrations {
    pub fn of(registrations: &[Registration], asked: &Asked, files: &MemberFiles) -> Self {
        let is_seeded = registrations.iter().any(|one| one.seed.is_some());
        let mut removal = vec![text("evc_confirm_remove_reg_title")];
        if asked.is_tournament && is_seeded {
            removal.push(text("tn_remove_seeded_warning"));
        }
        Self {
            title: text_with(
                "evc_registrations_title",
                &[("count", &registrations.len().to_string())],
            ),
            is_tournament: asked.is_tournament,
            has_form: asked.has_form,
            removal: removal.join("\n\n"),
            rows: registrations
                .iter()
                .map(|one| Row::of(one, asked, files))
                .collect(),
        }
    }
}

impl Row {
    fn of(registration: &Registration, asked: &Asked, files: &MemberFiles) -> Self {
        let name = first_name(&[&registration.username, &registration.user_tag]);
        let team: Vec<&str> = registration
            .team_members
            .iter()
            .flatten()
            .map(|member| member.name.as_str())
            .collect();
        let answers = registration
            .form_data
            .as_ref()
            .filter(|form| form.is_object() || form.is_array())
            .map(answer_lines);
        Self {
            seed: registration
                .seed
                .map_or_else(|| "—".to_string(), |seed| seed.to_string()),
            team: registration.team_name.clone().unwrap_or_default(),
            member: files.show(
                &registration.user_id,
                name,
                registration.avatar_url.as_deref(),
            ),
            with: if team.is_empty() {
                String::new()
            } else {
                text_with("tn_with_members", &[("names", &team.join(", "))])
            },
            date: date_and_time(&registration.created_at, asked.zone),
            has_answers: answers.is_some(),
            answers: answers.unwrap_or_default(),
            removes: format!(
                "{}/registrations/{}/delete",
                asked.address,
                runique::urlencoding::encode(&registration.user_id)
            ),
        }
    }
}

/// The answers as a page writes them: a list is read with commas.
fn answer_lines(form: &Value) -> Vec<Written> {
    fn shown(value: &Value) -> String {
        match value {
            Value::Null => String::new(),
            Value::String(text) => text.clone(),
            Value::Array(items) => items.iter().map(shown).collect::<Vec<_>>().join(","),
            other => other.to_string(),
        }
    }
    match form {
        Value::Object(answers) => answers
            .iter()
            .map(|(question, answer)| Written {
                question: question.clone(),
                answer: shown(answer),
            })
            .collect(),
        Value::Array(answers) => answers
            .iter()
            .enumerate()
            .map(|(place, answer)| Written {
                question: place.to_string(),
                answer: shown(answer),
            })
            .collect(),
        _ => Vec::new(),
    }
}

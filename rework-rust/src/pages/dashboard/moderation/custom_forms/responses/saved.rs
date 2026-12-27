//! The answers, as they are kept.
use std::collections::HashSet;

use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use super::{READ, export::HEADING};
use dashboard_frame::visit::member_visit::Visit;
use guild_custom_forms as custom_forms;
use tools::answers::route_answers::{path_with, query_in, read_answer};

/// `/custom-forms/{id}`.
#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) form: Form,
}

#[derive(Deserialize)]
pub(super) struct Form {
    pub(super) name: String,
    pub(super) structure: Option<Structure>,
}

#[derive(Deserialize)]
pub(super) struct Structure {
    #[serde(default)]
    pub(super) fields: Vec<Question>,
}

#[derive(Deserialize)]
pub struct Question {
    pub id: String,
    pub label: String,
    #[serde(rename = "type")]
    pub kind: String,
    #[serde(default)]
    pub options: Vec<String>,
}

/// `/custom-forms/{id}/submissions`.
#[derive(Deserialize)]
pub(super) struct Submissions {
    pub(super) submissions: Vec<Submission>,
    pub(super) total: usize,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Submission {
    pub(super) id: String,
    pub(super) user_id: Option<String>,
    pub(super) username: Option<String>,
    pub(super) user_tag: Option<String>,
    pub(super) avatar_url: Option<String>,
    /// The server of the network it was sent on.
    pub(super) origin_guild_id: Option<String>,
    /// By question.
    pub data: Option<Map<String, Value>>,
    pub(super) created_at: String,
}

pub(super) async fn read(
    visit: &Visit,
    form: &str,
    from: usize,
    count: usize,
) -> Option<Submissions> {
    read_answer(async {
        let part = query_in(&format!("/submissions?limit={count}&offset={from}"))?;
        let path = path_with("form_id", form)?;
        custom_forms::submissions::read(visit.engine(), visit.member.clone(), path, part).await
    })
    .await
}

/// All of them; those read until then if the next ones can't be.
pub(super) async fn every(visit: &Visit, form: &str) -> Option<Submissions> {
    let mut all = read(visit, form, 0, READ).await?;
    let mut from = all.submissions.len();
    let mut known: HashSet<String> = HashSet::new();
    if from < all.total {
        known.extend(all.submissions.iter().map(|one| one.id.clone()));
    }
    while from < all.total {
        let Some(next) = read(visit, form, from, READ).await else {
            break;
        };
        if next.submissions.is_empty() {
            all.total = all.submissions.len();
            break;
        }
        from += next.submissions.len();
        // One that comes meanwhile moves the others.
        for one in next.submissions {
            if known.insert(one.id.clone()) {
                all.submissions.push(one);
            }
        }
        all.total = next.total.max(all.submissions.len());
    }
    if from >= all.total {
        all.total = all.submissions.len();
    }
    Some(all)
}

pub(super) fn answerable_questions(questions: &[Question]) -> Vec<&Question> {
    questions
        .iter()
        .filter(|question| question.kind != HEADING)
        .collect()
}

/// An answer in one line.
pub fn answer_text(answer: &Value) -> String {
    match answer {
        Value::Null => String::new(),
        Value::String(text) => text.clone(),
        Value::Array(all) => all.iter().map(answer_text).collect::<Vec<_>>().join(", "),
        other => other.to_string(),
    }
}

impl Submission {
    /// What was answered to a question, if anything was.
    pub fn answer(&self, question: &str) -> Option<&Value> {
        self.data
            .as_ref()?
            .get(question)
            .filter(|answer| !answer.is_null() && answer.as_str() != Some(""))
    }

    pub(super) fn words(&self) -> String {
        [
            self.user_id.as_deref(),
            self.username.as_deref(),
            self.user_tag.as_deref(),
            Some(&self.id),
        ]
        .into_iter()
        .flatten()
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase()
    }
}

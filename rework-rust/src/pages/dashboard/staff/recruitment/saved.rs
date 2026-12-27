//! What the bot answers about the candidatures, and about the forms they came
//! from.
use std::{borrow::Cow, collections::HashMap, mem};

use runique::prelude::serde_json::Value as Json;
use runique::prelude::*;

use tools::writing::translated_texts::text;

/// A path nobody wrote has this one step, as `recruitmentSteps` of the bot.
const USUAL_STEP: &str = "Entretien oral";
const LONGEST_STEP_NAME: usize = 60;
const MOST_STEPS: usize = 10;

/// `/recruitment/candidatures`, the latest first.
#[derive(Deserialize)]
pub struct CandidaturesAnswer {
    #[serde(default)]
    candidatures: Vec<Json>,
}

impl CandidaturesAnswer {
    /// One that can't be read is left out. `keeps_sent`: for the JSON file.
    pub fn read(self, keeps_sent: bool) -> Vec<Candidate> {
        let read = |sent: Json| {
            Some(if keeps_sent {
                Candidate {
                    read: Candidature::deserialize(&sent).ok()?,
                    sent: Some(sent),
                }
            } else {
                Candidate {
                    read: Candidature::deserialize(sent).ok()?,
                    sent: None,
                }
            })
        };
        self.candidatures.into_iter().filter_map(read).collect()
    }
}

pub struct Candidate {
    /// As the bot gave it, for the JSON file alone.
    pub sent: Option<Json>,
    pub read: Candidature,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Candidature {
    pub id: String,
    pub status: String,
    pub step_index: Option<i64>,
    pub created_at: String,
    custom_form_id: Option<String>,
    form_id: Option<String>,
    pub username: Option<String>,
    pub discord_id: Option<String>,
    pub email: Option<String>,
    pub notes: Option<String>,
    data: Option<Json>,
    pub auto_rejected: Option<bool>,
    pub auto_reject_reason: Option<String>,
    pub rejection_reason: Option<String>,
    pub oral_notes: Option<String>,
    pub ticket_channel_id: Option<String>,
    pub reapply_after: Option<String>,
}

impl Candidature {
    /// The form it answers; empty when it has none.
    pub fn form(&self) -> &str {
        filled(&self.custom_form_id)
            .or_else(|| filled(&self.form_id))
            .unwrap_or_default()
    }

    pub fn name(&self) -> Cow<'_, str> {
        match self.username.as_deref() {
            Some(name) if !name.is_empty() => name.into(),
            _ => text("recruit_anonymous").into(),
        }
    }

    pub fn sent_at(&self) -> Option<DateTime<Utc>> {
        self.created_at.parse().ok()
    }

    /// The questions answered, with what was written: in the order of the
    /// form, the ones it doesn't know after.
    pub fn answers(&self, forms: &Forms) -> Vec<(&str, Cow<'_, str>)> {
        let Some(data) = self.data.as_ref().and_then(Json::as_object) else {
            return Vec::new();
        };
        let mut answers: Vec<_> = data
            .iter()
            .filter(|(_, value)| match value {
                Json::Null | Json::Object(_) => false,
                Json::String(written) => !written.is_empty(),
                _ => true,
            })
            .map(|(question, value)| (question.as_str(), answer_text(value)))
            .collect();
        answers.sort_by_key(|(question, _)| forms.rank(question));
        answers
    }
}

pub fn filled(id: &Option<String>) -> Option<&str> {
    id.as_deref().filter(|id| !id.is_empty())
}

/// An answer as a text: the picked ones of a list side by side.
fn answer_text(value: &Json) -> Cow<'_, str> {
    fn one(value: &Json) -> Cow<'_, str> {
        match value {
            Json::String(text) => text.into(),
            Json::Null => "".into(),
            other => other.to_string().into(),
        }
    }
    match value {
        Json::Array(picked) => picked.iter().map(one).collect::<Vec<_>>().join(", ").into(),
        other => one(other),
    }
}

/// `/recruitment/forms`, or `/custom-forms?includeStructure=true`.
#[derive(Deserialize)]
pub struct FormsAnswer {
    #[serde(default)]
    pub forms: Vec<Json>,
}

/// What the page knows of the forms: their names, their questions, their paths.
#[derive(Default)]
pub struct Forms {
    names: HashMap<String, String>,
    paths: HashMap<String, Json>,
    questions: HashMap<String, String>,
    /// Where each question comes in its form.
    ranks: HashMap<String, usize>,
}

impl Forms {
    /// A list the bot didn't give is left out; of two forms with the same id,
    /// the last one counts.
    pub fn read(answers: [Option<FormsAnswer>; 2]) -> Self {
        let mut known = Self::default();
        let text_of = |part: &mut Json, key: &str| match part.get_mut(key) {
            Some(Json::String(text)) if !text.is_empty() => Some(mem::take(text)),
            _ => None,
        };
        let forms = answers
            .into_iter()
            .flatten()
            .flat_map(|answer| answer.forms);
        for mut form in forms {
            let Some(id) = text_of(&mut form, "id") else {
                continue;
            };
            if let Some(name) = text_of(&mut form, "name") {
                known.names.insert(id.clone(), name);
            }
            let path = form.get_mut("recruitmentFlow").map(Json::take);
            if let Some(path) = path.filter(Json::is_object) {
                known.paths.insert(id, path);
            }
            let questions = form
                .pointer_mut("/structure/fields")
                .and_then(Json::as_array_mut);
            for (rank, question) in questions.into_iter().flatten().enumerate() {
                let (Some(id), Some(label)) = (text_of(question, "id"), text_of(question, "label"))
                else {
                    continue;
                };
                known.ranks.insert(id.clone(), rank);
                known.questions.insert(id, label);
            }
        }
        known
    }

    pub fn name(&self, id: &str) -> Option<&str> {
        self.names.get(id).map(String::as_str)
    }

    /// The name of the form, or its id.
    pub fn name_or_id<'a>(&'a self, id: &'a str) -> &'a str {
        self.name(id).unwrap_or(id)
    }

    /// The question asked, or its id when no form has it.
    pub fn question<'a>(&'a self, id: &'a str) -> &'a str {
        self.questions.get(id).map_or(id, String::as_str)
    }

    fn rank(&self, question: &str) -> usize {
        self.ranks.get(question).copied().unwrap_or(usize::MAX)
    }

    /// The steps between a candidature and its acceptance, by name.
    pub fn steps(&self, form: &str) -> Vec<&str> {
        let written = self.paths.get(form).and_then(|path| path.get("steps"));
        let Some(steps) = written.and_then(Json::as_array) else {
            return vec![USUAL_STEP];
        };
        steps
            .iter()
            .filter_map(|step| step.get("name").and_then(Json::as_str))
            .map(|name| {
                let name = name.trim();
                let end = name.char_indices().nth(LONGEST_STEP_NAME);
                end.map_or(name, |(end, _)| &name[..end])
            })
            .filter(|name| !name.is_empty())
            .take(MOST_STEPS)
            .collect()
    }
}

/// A form of Google, among those of `/recruitment/forms`.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct GoogleForm {
    pub id: String,
    pub name: String,
    pub description: Option<String>,
    pub is_active: Option<bool>,
    pub api_key: Option<ApiKey>,
    structure: Option<Json>,
    #[serde(rename = "_count")]
    count: Option<Count>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct ApiKey {
    pub display_key: String,
}

#[derive(Deserialize)]
struct Count {
    candidatures: Option<i64>,
}

impl GoogleForm {
    /// `None` for a form of another kind, or one that can't be read.
    pub fn read(form: Json) -> Option<Self> {
        let form = Self::deserialize(form).ok()?;
        let kind = form.structure.as_ref()?.get("type")?.as_str()?;
        (kind == "google").then_some(form)
    }

    pub fn received(&self) -> i64 {
        let count = self.count.as_ref().and_then(|count| count.candidatures);
        count.unwrap_or_default()
    }
}

/// `/recruitment/tutors`.
#[derive(Deserialize)]
pub struct TutorsAnswer {
    #[serde(default)]
    pub tutors: Vec<Tutor>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Tutor {
    pub user_id: String,
    pub display_name: Option<String>,
    pub username: Option<String>,
    pub grade: String,
}

/// `/staff/hierarchies`.
#[derive(Deserialize)]
pub struct HierarchiesAnswer {
    #[serde(default)]
    pub hierarchies: Vec<Hierarchy>,
}

#[derive(Deserialize)]
pub struct Hierarchy {
    pub id: String,
    pub name: String,
    #[serde(default)]
    pub roles: Vec<Grade>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Grade {
    pub name: String,
    pub sort_order: Option<i64>,
}

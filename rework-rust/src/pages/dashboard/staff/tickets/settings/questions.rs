//! A question a ticket asks before it opens.
use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use super::{
    choices::{string, strings},
    ticket_kinds::new_id,
};
use tools::writing::translated_texts::text_with;

#[derive(Serialize)]
pub struct Question {
    /// Its number among those of its kind.
    pub(super) at: usize,
    pub(super) id: String,
    pub(super) label: String,
    pub(super) placeholder: String,
    pub(super) style: String,
    pub(super) required: bool,
    pub(super) choices: String,
    /// The question asked before whose answer decides of this one, and that answer;
    /// empty when it is asked to everyone.
    pub(super) show_if_field: String,
    pub(super) show_if_value: String,
}

impl Question {
    /// One more, the `place`th of its kind.
    pub fn new(at: usize, place: usize) -> Self {
        Self {
            at,
            id: format!("field_{}", new_id::<4>()),
            label: text_with(
                "e1_tickets_default_question_label",
                &[("index", &place.to_string())],
            ),
            placeholder: String::new(),
            style: "SHORT".to_string(),
            required: true,
            choices: String::new(),
            show_if_field: String::new(),
            show_if_value: String::new(),
        }
    }
}

/// Those of the kind `saved`, the line `at` of the form.
pub(super) fn questions_of(at: usize, saved: &Map<String, Value>) -> Vec<Question> {
    saved
        .get("formCustomFields")
        .and_then(Value::as_array)
        .map(Vec::as_slice)
        .unwrap_or_default()
        .iter()
        .filter_map(Value::as_object)
        .enumerate()
        .map(|(number, field)| {
            let id = string(field, "id").trim().to_string();
            let style = string(field, "style");
            let condition = field.get("showIf").and_then(Value::as_object);
            let answers = condition.map(|condition| strings(condition, "equals"));
            Question {
                at: number,
                // An empty one would be twice in the form of Discord, which
                // then refuses it whole.
                id: if id.is_empty() {
                    format!("field_{}_{}", at + 1, number + 1)
                } else {
                    id
                },
                label: string(field, "label"),
                placeholder: string(field, "placeholder"),
                style: if style.is_empty() {
                    "SHORT".to_string()
                } else {
                    style
                },
                required: field.get("required") != Some(&Value::Bool(false)),
                choices: strings(field, "choices").join(", "),
                show_if_field: condition
                    .map(|condition| string(condition, "fieldId"))
                    .unwrap_or_default(),
                show_if_value: answers
                    .and_then(|answers| answers.into_iter().next())
                    .unwrap_or_default(),
            }
        })
        .collect()
}

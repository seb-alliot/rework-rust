//! A question a ticket asks before it opens.
use std::borrow::Cow;

use runique::prelude::{
    serde_json::{Map, Value},
    *,
};

use super::{
    choices::{objects, string, strings},
    ticket_kinds::new_id,
};
use tools::writing::translated_texts::text_with;

#[derive(Serialize)]
pub struct Question<'a> {
    /// Its number among those of its kind.
    pub(super) at: usize,
    pub(super) id: Cow<'a, str>,
    pub(super) label: Cow<'a, str>,
    pub(super) placeholder: &'a str,
    pub(super) style: &'a str,
    pub(super) required: bool,
    pub(super) choices: String,
    /// The question asked before whose answer decides of this one, and that answer;
    /// empty when it is asked to everyone.
    pub(super) show_if_field: &'a str,
    pub(super) show_if_value: &'a str,
}

impl Question<'_> {
    /// One more, the `place`th of its kind.
    pub fn new(at: usize, place: usize) -> Self {
        Self {
            at,
            id: format!("field_{}", new_id::<4>()).into(),
            label: text_with(
                "e1_tickets_default_question_label",
                &[("index", &place.to_string())],
            )
            .into(),
            placeholder: "",
            style: "SHORT",
            required: true,
            choices: String::new(),
            show_if_field: "",
            show_if_value: "",
        }
    }
}

/// Those of the kind `saved`, the line `at` of the form.
pub(super) fn questions_of(at: usize, saved: &Map<String, Value>) -> Vec<Question<'_>> {
    objects(saved, "formCustomFields")
        .enumerate()
        .map(|(number, field)| {
            let id = string(field, "id").trim();
            let style = string(field, "style");
            let condition = field.get("showIf").and_then(Value::as_object);
            let answers = condition.map(|condition| strings(condition, "equals"));
            Question {
                at: number,
                // An empty one would be twice in the form of Discord, which
                // then refuses it whole.
                id: if id.is_empty() {
                    format!("field_{}_{}", at + 1, number + 1).into()
                } else {
                    id.into()
                },
                label: string(field, "label").into(),
                placeholder: string(field, "placeholder"),
                style: if style.is_empty() { "SHORT" } else { style },
                required: field.get("required") != Some(&Value::Bool(false)),
                choices: strings(field, "choices").join(", "),
                show_if_field: condition.map_or("", |condition| string(condition, "fieldId")),
                show_if_value: answers
                    .and_then(|answers| answers.first().copied())
                    .unwrap_or_default(),
            }
        })
        .collect()
}

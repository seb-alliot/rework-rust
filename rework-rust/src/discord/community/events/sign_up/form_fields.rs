//! The questions of a form Discord can ask: a few lines of text.
use runique::{
    prelude::serde_json::{Map, Value},
    translation::Lang,
};

use crate::ANSWERED_FORM;
use base_writing::sent_values::{cut_text, text};
use discord_shared::{
    language::said,
    screens::forms::{Form, TextField},
    sending::calls::FormCall,
};
use entities_questionnaires::custom_form as form;

const LONGEST_LABEL: usize = 45;
const LONGEST_HINT: usize = 100;
const MOST_QUESTIONS: usize = 5;
const WRITTEN: [&str; 5] = ["short_text", "paragraph", "email", "number", "date"];

/// The form as Discord opens it; `event_id`: the one it signs up to.
pub fn form(asked: &form::Model, event_id: &str, lang: Lang) -> Form {
    let name = format!("{ANSWERED_FORM}{}:{event_id}", asked.id);
    let title = cut_text(text(asked.structure.get("title")), LONGEST_LABEL);
    let opened = Form::new(name, title);
    let questions = questions(&asked.structure, MOST_QUESTIONS);
    if questions.is_empty() {
        let label = said(lang, "y2_cf_your_message");
        return opened.with(label, TextField::paragraph("default_response"));
    }
    with_questions(opened, questions)
}

/// The first questions answered by a text, `most` of them: their label and their field.
pub fn questions(structure: &Value, most: usize) -> Vec<(String, TextField)> {
    let all = structure["fields"].as_array().into_iter().flatten();
    let written = all.filter_map(|asked| {
        let kind = asked["type"].as_str()?;
        WRITTEN.contains(&kind).then_some(())?;
        let id = asked["id"].as_str()?;
        let mut field = match kind {
            "paragraph" => TextField::paragraph(id),
            _ => TextField::line(id),
        };
        if asked["required"].as_bool() != Some(true) {
            field = field.optional();
        }
        let hint = text(asked.get("description"));
        if !hint.is_empty() {
            field = field.hint(cut_text(hint, LONGEST_HINT));
        }
        let label = cut_text(text(asked.get("label")), LONGEST_LABEL);
        Some((label.to_string(), field))
    });
    written.take(most).collect()
}

pub fn with_questions(form: Form, questions: Vec<(String, TextField)>) -> Form {
    questions
        .into_iter()
        .fold(form, |form, (label, field)| form.with(label, field))
}

/// What was answered, by question.
pub fn answers(call: &FormCall) -> Value {
    let texts = call.texts().into_iter();
    let answers: Map<String, Value> = texts
        .map(|(name, text)| (name.to_string(), Value::from(text)))
        .collect();
    Value::Object(answers)
}

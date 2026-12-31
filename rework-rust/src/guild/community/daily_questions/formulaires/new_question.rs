//! `POST /dashboard/{guild_id}/daily-questions/series/{series_id}/ask`: a question for a
//! series, saved by `guild_daily_questions::questions::add_sent`.
use runique::{
    prelude::{serde_json::json, *},
    translation::t,
};

use crate::written_question::{Fault, WrittenQuestion};
use entities_community_life::daily_question;
use form_shared::{leave_labels_to_page, sent_columns::as_typed, settings_parts::field_text};

const PROMPT: &str = "prompt";
/// One on each line of the page, lists in the database.
const CHOICES: &str = "choices";
const ANSWERS: &str = "answers";

#[form(schema = daily_question, fields = [prompt, choices, answers])]
pub struct NewQuestion;

impl NewQuestion {
    pub const NAME: &'static str = "question";

    pub fn prompt(&self) -> String {
        self.cleaned(PROMPT).unwrap_or_default()
    }
}

#[async_trait]
impl RuniqueForm for NewQuestion {
    fn customize(form: &mut Forms) {
        as_typed(form, &[PROMPT, CHOICES, ANSWERS]);
        if let Some(field) = form.field_mut(PROMPT) {
            field.set_required(true, Some(t(Fault::Prompt.text()).as_ref()));
        }
        leave_labels_to_page(form);
    }

    async fn clean(&mut self) -> Result<(), StrMap> {
        let sent = |name| field_text(self.forms(), name);
        let read =
            WrittenQuestion::read(sent(PROMPT), sent(CHOICES).lines(), sent(ANSWERS).lines());
        let written = read.map_err(|fault| {
            let name = match fault {
                Fault::Prompt => PROMPT,
                Fault::Choices => CHOICES,
                Fault::Answers => ANSWERS,
            };
            StrMap::from([(name.to_string(), t(fault.text()).into_owned())])
        })?;
        self.add_value(PROMPT, &written.prompt)
            .add_value(CHOICES, &json!(written.choices).to_string())
            .add_value(ANSWERS, &json!(written.answers).to_string());
        Ok(())
    }
}

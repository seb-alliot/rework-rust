//! `POST /dashboard/{guild_id}/fun/riddles/add` and `…/riddles/{riddle_id}/change`: a
//! riddle told in emojis, saved by `guild::fun::emoji_riddles`.
use runique::{
    prelude::{serde_json::json, *},
    translation::{t, tf},
};

use base::common::{web::sent_values::length, writing::format::without_accents};
use entities_community_life::fun_emoji_riddle;
use form_shared::{leave_labels_to_page, refuse_saying, settings_parts::field_text};

const MOST_ANSWERS: usize = 10;
/// Of the emojis, and of each answer.
const LONGEST: usize = 100;

const EMOJIS: &str = "emojis";
/// One on each line of the page, a list in the database.
const ANSWERS: &str = "answers";

#[form(schema = fun_emoji_riddle, fields = [emojis, answers])]
pub struct EmojiRiddle;

impl EmojiRiddle {
    /// `{riddle_id}` of the address names the row to change.
    pub const NAME: &'static str = "riddle";

    pub fn emojis(&self) -> String {
        self.cleaned(EMOJIS).unwrap_or_default()
    }

    /// The accepted answers, once the form is valid.
    pub fn answers(&self) -> Vec<String> {
        self.cleaned(ANSWERS).unwrap_or_default()
    }

    /// Why `emojis` can't tell a riddle.
    pub fn check_emojis(emojis: &str) -> Result<(), String> {
        if emojis.is_empty() {
            Err(t("api.riddle_needs_emojis").into_owned())
        } else if length(emojis) > LONGEST {
            Err(t("api.riddle_too_long").into_owned())
        } else {
            Ok(())
        }
    }

    /// Those of the answers `sent` that are kept: each once, as the bot compares them.
    pub fn accepted<'a>(sent: impl Iterator<Item = &'a str>) -> Result<Vec<String>, String> {
        let mut known = HashSet::new();
        let mut answers = Vec::new();
        for answer in sent.map(str::trim) {
            // Punctuation alone could never be guessed.
            let key = compared(answer);
            if key.is_empty() || known.contains(&key) {
                continue;
            }
            if length(answer) > LONGEST {
                return Err(t("api.riddle_answer_too_long").into_owned());
            }
            known.insert(key);
            answers.push(answer.to_string());
        }
        if answers.is_empty() {
            Err(t("api.riddle_needs_answer").into_owned())
        } else if answers.len() > MOST_ANSWERS {
            Err(tf("api.riddle_too_many_answers", &[MOST_ANSWERS]))
        } else {
            Ok(answers)
        }
    }
}

/// An answer as the bot compares it: without accents, case nor punctuation, in
/// any writing.
fn compared(answer: &str) -> String {
    let kept: String = without_accents(answer)
        .chars()
        .filter(|letter| letter.is_alphanumeric() || *letter == ' ')
        .collect();
    kept.split_whitespace().collect::<Vec<_>>().join(" ")
}

#[async_trait]
impl RuniqueForm for EmojiRiddle {
    fn customize(form: &mut Forms) {
        // As typed: an emoji of a server is written `<:name:id>`.
        for name in [EMOJIS, ANSWERS] {
            let mut field = TextField::plaintext(name);
            field.set_required(true, Some(&t("dashboard.fun_riddles_error_incomplete")));
            form.field(&field);
        }
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let checked = match name {
            EMOJIS => Self::check_emojis(&self.emojis()),
            ANSWERS => Self::accepted(field_text(self.forms(), name).lines()).map(|answers| {
                self.add_value(name, &json!(answers).to_string());
            }),
            _ => Ok(()),
        };
        match checked {
            Ok(()) => true,
            Err(why) => refuse_saying(self.forms_mut(), name, why),
        }
    }
}

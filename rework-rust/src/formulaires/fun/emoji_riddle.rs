//! `POST /api/dashboard/guilds/{guild_id}/fun/emoji-riddles` and
//! `PATCH /api/dashboard/guilds/{guild_id}/fun/emoji-riddles/{riddle_id}`: a
//! riddle told in emojis (`guild::fun::emoji_riddles::add`,
//! `guild::fun::emoji_riddles::change`). `answers` goes as a JSON list.
use runique::{
    prelude::{serde_json::json, *},
    translation::{t, tf},
};

use crate::{
    common::{format::without_accents, sent_values::length},
    entities::fun_emoji_riddle,
    formulaires::shared::{leave_labels_to_page, refuse, refuse_saying},
};

const MOST_ANSWERS: usize = 10;
/// Of the emojis, and of each answer.
const LONGEST: usize = 100;

#[form(schema = fun_emoji_riddle, fields = [emojis, answers])]
pub struct EmojiRiddle;

impl EmojiRiddle {
    /// `{riddle_id}` of the address names the row to change.
    pub const NAME: &'static str = "riddle";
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
        leave_labels_to_page(form);
        for (name, why) in [
            ("emojis", "api.riddle_needs_emojis"),
            ("answers", "api.riddle_needs_answer"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(&t(why)));
            }
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "emojis" => {
                let emojis = self.cleaned::<String>(name).unwrap_or_default();
                length(&emojis) <= LONGEST || refuse(self.forms_mut(), name, "api.riddle_too_long")
            }
            "answers" => {
                let mut known = HashSet::new();
                let mut answers = self.cleaned::<Vec<String>>(name).unwrap_or_default();
                // Each once, as the bot compares them. Punctuation alone could
                // never be guessed.
                answers.retain(|answer| {
                    let key = compared(answer);
                    !key.is_empty() && known.insert(key)
                });
                let answers: Vec<&str> = answers.iter().map(|answer| answer.trim()).collect();
                if answers.iter().any(|answer| length(answer) > LONGEST) {
                    return refuse(self.forms_mut(), name, "api.riddle_answer_too_long");
                }
                if answers.is_empty() {
                    return refuse(self.forms_mut(), name, "api.riddle_needs_answer");
                }
                if answers.len() > MOST_ANSWERS {
                    let why = tf("api.riddle_too_many_answers", &[MOST_ANSWERS]);
                    return refuse_saying(self.forms_mut(), name, why);
                }
                self.add_value(name, &json!(answers).to_string());
                true
            }
            _ => true,
        }
    }
}

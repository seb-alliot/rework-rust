//! `PATCH /api/admin/banned-words/{word_id}`: a word refused on every server
//! (`administration::banned_words::edit`).
use runique::{prelude::*, translation::t};

use crate::{
    common::sent_values::cut,
    entities::banned_word,
    formulaires::shared::{leave_labels_to_page, refuse},
    guild::automod::banned_words::{CATEGORIES, LONGEST_WORD, is_reserved},
};

#[form(schema = banned_word, fields = [word, category, enabled])]
pub struct GlobalWord;

impl GlobalWord {
    /// `save` changes the word of the address, `{word_id}`.
    pub const NAME: &'static str = "word";
}

#[async_trait]
impl RuniqueForm for GlobalWord {
    fn customize(form: &mut Forms) {
        if let Some(word) = form.field_mut("word") {
            word.set_required(true, Some(&t("api.global_word_empty")));
        }
        form.field_required("category", false);
        leave_labels_to_page(form);
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let sent = self.form.fields()[name].value();
        let kept = match name {
            _ if sent.is_empty() => return true,
            // As it is compared: without capitals.
            "word" => {
                let word = cut(&sent.to_lowercase(), LONGEST_WORD).to_string();
                if is_reserved(word.trim()) {
                    return refuse(self.forms_mut(), name, "api.banned_word_reserved");
                }
                word
            }
            "category" if !CATEGORIES.contains(&sent) => CATEGORIES[0].to_string(),
            _ => return true,
        };
        self.add_value(name, &kept);
        true
    }
}

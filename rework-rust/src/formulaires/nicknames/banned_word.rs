//! `POST /dashboard/{guild_id}/security/filters/nicknames`: a word refused in
//! nicknames.
use runique::{prelude::*, translation::t};

use crate::{
    common::{response::Failure, sent_values::cut},
    entities::banned_word,
    formulaires::shared::{leave_labels_to_page, refuse},
    guild::{
        access::InGuild,
        automod::banned_words::{self, CATEGORIES, LONGEST_WORD, is_reserved},
    },
};

#[form(schema = banned_word, fields = [word, category])]
pub struct BannedWord;

impl BannedWord {
    pub const NAME: &'static str = "word";

    /// Adds what was sent, once valid, to the list of the server.
    pub async fn add(&self, engine: &AEngine, member: &InGuild) -> Result<(), Failure> {
        let word = self.cleaned::<String>("word").unwrap_or_default();
        let category = self.cleaned::<String>("category").unwrap_or_default();
        banned_words::add(engine, member, &word, &category).await
    }
}

#[async_trait]
impl RuniqueForm for BannedWord {
    fn customize(form: &mut Forms) {
        let categories = CATEGORIES.map(|category| {
            let label = t(&format!("dashboard.nm_cat_{category}"));
            (category.to_string(), label.into_owned())
        });
        form.field_choices("category", "", categories.into());
        leave_labels_to_page(form);
        if let Some(word) = form.field_mut("word") {
            word.set_required(true, Some(&t("api.banned_word_missing")));
        }
        let ask = t("dashboard.nm_word_placeholder");
        // `data-not-among`: a word already shown isn't sent.
        form.field_placeholder("word", &ask)
            .field_attr("word", "maxlength", &LONGEST_WORD.to_string())
            .field_attr("word", "aria-label", &ask)
            .field_attr("word", "autocomplete", "off")
            .field_attr("word", "data-not-among", "#nickname-words [data-word]")
            .field_attr("word", "data-already", &t("dashboard.nm_word_exists"))
            .field_required("category", false)
            .field_attr("category", "aria-label", &t("dashboard.nm_col_category"));
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "word" => {
                // Lower case may be longer: the cut comes after.
                let sent = self.cleaned::<String>(name).unwrap_or_default();
                let lowered = sent.to_lowercase();
                let word = cut(&lowered, LONGEST_WORD);
                // It would refuse the nickname given in place of one.
                if is_reserved(word) {
                    return refuse(self.forms_mut(), name, "api.banned_word_reserved");
                }
                self.add_value(name, word);
            }
            "category" if self.cleaned::<String>(name).is_none() => {
                self.add_value(name, CATEGORIES[0]);
            }
            _ => {}
        }
        true
    }
}

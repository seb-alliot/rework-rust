//! `POST /dashboard/{guild_id}/security/filters/nicknames`: a word refused in
//! nicknames.
use runique::{
    prelude::*,
    translation::{Lang, t},
};

use base::common::{web::sent_values::cut_text, writing::languages::AVAILABLE};
use entities_protection::banned_word;
use form_shared::{leave_labels_to_page, refuse};

/// The families of words, the usual one first.
pub const CATEGORIES: [&str; 7] = [
    "custom",
    "racism",
    "threat",
    "sexual",
    "lgbtphobia",
    "hate",
    "insult",
];
pub const LONGEST_WORD: usize = 100;
/// What Discord allows in a nickname.
const LONGEST_NICKNAME: usize = 32;

/// The pieces of the nickname the moderation gives in place of a refused one,
/// in every language. A banned word holding one of them would get that
/// nickname refused in its turn.
static RESERVED: LazyLock<Vec<String>> = LazyLock::new(|| {
    let mut pieces: Vec<String> = Vec::new();
    for spoken in AVAILABLE {
        let nickname = Lang::from(spoken).get("bot.nickmod_safe_nickname");
        for piece in cut_text(nickname.trim(), LONGEST_NICKNAME).split('|') {
            let piece = piece.trim().to_lowercase();
            if !piece.is_empty() && !pieces.contains(&piece) {
                pieces.push(piece);
            }
        }
    }
    pieces
});

/// Whether refusing `word` would refuse the nickname given in place of one.
pub fn is_reserved(word: &str) -> bool {
    RESERVED.iter().any(|piece| word.contains(piece.as_str()))
}

#[form(schema = banned_word, fields = [word, category])]
pub struct BannedWord;

impl BannedWord {
    pub const NAME: &'static str = "word";

    /// The word sent, in lower case.
    pub fn word(&self) -> String {
        self.cleaned("word").unwrap_or_default()
    }

    pub fn category(&self) -> String {
        self.cleaned("category").unwrap_or_default()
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
                let word = cut_text(&lowered, LONGEST_WORD);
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

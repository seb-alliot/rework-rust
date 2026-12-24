//! A word to write before something is lost. The browser alone checks it
//! (`data-unsent`): the route never gets it. The page gives what is accepted,
//! as the `pattern` of the field.
use runique::prelude::*;

const WORD: &str = "word";

pub fn add_typed_word(form: &mut Forms) {
    form.field(&TextField::text(WORD));
    // Asked by attribute: the form would refuse the word that isn't sent.
    form.field_attr(WORD, "required", "")
        .field_attr(WORD, "data-unsent", "")
        .field_attr(WORD, "autocomplete", "off");
}

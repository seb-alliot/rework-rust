//! A page put at the top of the menu of a server, or taken away from there.
use crate::page_form::{
    Sent::{Words, WordsIfAny},
    page_form,
};

page_form!(
    /// `pinned`: `true` or `false`; without it, the other of what the page is.
    MenuPin,
    "menu_pin",
    &[("page", Words), ("pinned", WordsIfAny)],
);

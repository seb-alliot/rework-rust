//! The texts of the panel.
use runique::translation::Lang;

use discord_shared::language::{said, said_with};

/// The text `name` of the panel, without what all their names begin with.
pub fn panel(lang: Lang, name: &str) -> String {
    said(lang, &format!("panel_tempvoice_{name}"))
}

/// [`panel`], each `{key}` replaced by its value.
pub fn panel_with(lang: Lang, name: &str, values: &[(&str, &str)]) -> String {
    said_with(lang, &format!("panel_tempvoice_{name}"), values)
}

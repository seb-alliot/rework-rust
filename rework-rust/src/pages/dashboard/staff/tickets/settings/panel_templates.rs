//! The panels to start from: they fill the fields, and nothing is saved yet.
use runique::prelude::*;

use tools::writing::translated_texts::text;

#[derive(Serialize)]
pub(super) struct PanelTemplate {
    label: String,
    title: String,
    description: String,
    button: String,
    colour: &'static str,
}

pub(super) fn panel_templates() -> Vec<PanelTemplate> {
    [
        ("support", "#5865F2"),
        ("report", "#ED4245"),
        ("recruit", "#57F287"),
        ("shop", "#FEE75C"),
    ]
    .into_iter()
    .map(|(id, colour)| {
        let own = |part: &str| text(&format!("tkh_tpl_{id}{part}"));
        PanelTemplate {
            label: own(""),
            title: own("_title"),
            description: own("_desc"),
            button: own("_button"),
            colour,
        }
    })
    .collect()
}

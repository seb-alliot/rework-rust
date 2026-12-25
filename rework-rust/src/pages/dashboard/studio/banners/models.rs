//! What a banner starts from, and the choices of its settings.
use runique::prelude::Serialize;

use tools::writing::translated_texts::text;

/// A model: its title and its two colors. `value` also names the file.
#[derive(Serialize)]
pub(super) struct Model {
    value: &'static str,
    label: String,
    from: &'static str,
    to: &'static str,
}

/// As the component `studio_segmented` takes it.
#[derive(Serialize)]
pub(super) struct SegmentedChoice {
    value: &'static str,
    label: String,
}

pub(super) fn models() -> Vec<Model> {
    [
        ("announce", "banner_tpl_announce", "#4f46e5", "#0ea5e9"),
        ("giveaway", "banner_tpl_giveaway", "#db2777", "#f59e0b"),
        ("event", "banner_tpl_event", "#059669", "#0f766e"),
        ("recruit", "banner_tpl_recruit", "#111827", "#4338ca"),
    ]
    .into_iter()
    .map(|(value, label, from, to)| Model {
        value,
        label: text(label),
        from,
        to,
    })
    .collect()
}

/// Their dimensions are in `banners.js`.
pub(super) fn sizes() -> Vec<SegmentedChoice> {
    choices(&[
        ("embed", "banner_format_embed"),
        ("event", "banner_format_event"),
        ("server", "banner_format_server"),
        ("icon", "banner_format_icon"),
        ("splash", "banner_format_splash"),
    ])
}

pub(super) fn alignments() -> Vec<SegmentedChoice> {
    choices(&[
        ("left", "studio_pos_left"),
        ("center", "banner_align_center"),
    ])
}

fn choices(all: &[(&'static str, &str)]) -> Vec<SegmentedChoice> {
    all.iter()
        .map(|(value, label)| SegmentedChoice {
            value,
            label: text(label),
        })
        .collect()
}

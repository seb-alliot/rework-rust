//! A prepared answer in the list.
use runique::prelude::*;

use super::bot_answers::Macro;
use pages_core::dashboard::shared::{
    discord::discord_text::{Piece, pieces},
    writing::translated_texts::{text, text_with},
};

/// The colors a category may take, always the same for a name.
const CATEGORY_TONES: [&str; 6] = ["primary", "sky", "purple", "warning", "success", "error"];

#[derive(Serialize)]
pub(super) struct Card {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) emoji: Option<Vec<Piece>>,
    pub(super) category: Option<String>,
    tone: &'static str,
    /// What the search looks in.
    words: String,
    is_auto: bool,
    pub(super) enabled: bool,
    switch_label: String,
    pub(super) content: String,
    chips: Vec<String>,
    uses: String,
    /// Against the most used one, out of 100.
    bar: f64,
    edit: String,
    /// For who deletes.
    deletion: Option<String>,
}

impl Card {
    pub(super) fn of(each: &Macro, tab: &str, most: f64, deletes: bool) -> Self {
        let category = each.category.clone().filter(|name| !name.is_empty());
        let chips = [
            (each.set_ticket_type_id.is_some(), "tmac_sum_retype"),
            (each.add_role_id.is_some(), "tmac_sum_add_role"),
            (each.remove_role_id.is_some(), "tmac_sum_remove_role"),
            (each.request_satisfaction, "tmac_sum_survey"),
            (each.close_ticket, "tmac_sum_close"),
        ];
        let words = [
            &each.name,
            category.as_deref().unwrap_or_default(),
            &each.content,
        ]
        .into_iter()
        .chain(each.keywords.iter().map(String::as_str))
        .collect::<Vec<_>>()
        .join("\n")
        .to_lowercase();
        Self {
            id: each.id.clone(),
            name: each.name.clone(),
            emoji: each
                .emoji
                .as_deref()
                .filter(|emoji| !emoji.is_empty())
                .map(pieces),
            tone: category.as_deref().map_or("primary", tone_of),
            category,
            words,
            is_auto: each.auto_send_on_open,
            enabled: each.enabled,
            switch_label: text_with("tkm2_toggle", &[("name", &each.name)]),
            content: each.content.clone(),
            chips: chips
                .into_iter()
                .filter(|(is_on, _)| *is_on)
                .map(|(_, label)| text(label))
                .collect(),
            uses: if each.usage_count == 1 {
                text("tmac_uses_one")
            } else {
                text_with(
                    "tmac_uses_many",
                    &[("count", &each.usage_count.to_string())],
                )
            },
            bar: (each.usage_count as f64 / most * 100.0).round(),
            edit: format!("{tab}?macro={}", urlencoding::encode(&each.id)),
            deletion: deletes.then(|| text_with("tmac_delete_desc", &[("name", &each.name)])),
        }
    }
}

/// The same color for the same name, from one visit to the next.
fn tone_of(name: &str) -> &'static str {
    let hash = name.encode_utf16().fold(0_u32, |hash, unit| {
        hash.wrapping_mul(31).wrapping_add(u32::from(unit))
    });
    CATEGORY_TONES[hash as usize % CATEGORY_TONES.len()]
}

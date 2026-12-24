//! The filter of the hate symbols.
use super::single_field_row;
use page_settings_cards::{Card, Config, Labels, Row, Tick, choice, listed};
use pages_core::dashboard::shared::writing::translated_texts::text;

const HATE_ACTIONS: Labels = &[
    ("DELETE_AND_WARN", "am_action_delete_warn"),
    ("DELETE_ONLY", "am_action_delete_silent"),
    ("TIMEOUT", "am_action_block_timeout"),
];

/// The symbols of `@kotbo/shared` (`HATE_SYMBOLS`): id, sign, whether it is
/// also religious.
const HATE_SYMBOLS: [(&str, &str, bool); 5] = [
    ("swastika", "卐", true),
    ("manji", "卍", true),
    ("svasti_tibetan", "࿕", true),
    ("ss_runes", "ᛋᛋ", false),
    ("ss_lightning", "ϟϟ", false),
];

pub(super) fn hate(config: &Config) -> Card {
    let allowed = listed(config, "hateSymbolsAllowed");
    Card::new(text("am_hate_title"), "am_hate_desc", "shield", Vec::new()).switched(
        config,
        "hateSymbolsEnabled",
        vec![
            single_field_row(choice(
                config,
                "hateSymbolsAction",
                "am_action_label",
                HATE_ACTIONS,
                "",
            )),
            Row::Boxes {
                title: text("am_hate_allowed_label"),
                help: text("am_hate_allowed_hint"),
                unlisted: "hateSymbolsAllowed",
                boxes: HATE_SYMBOLS
                    .iter()
                    .map(|&(id, sign, religious)| Tick {
                        name: id.to_string(),
                        label: format!("{sign}  {}", text(&format!("am_hate_sym_{id}"))),
                        help: if religious {
                            text("am_hate_religious")
                        } else {
                            String::new()
                        },
                        is_on: !allowed.iter().any(|allowed| allowed == id),
                    })
                    .collect(),
                when: None,
            },
        ],
    )
}

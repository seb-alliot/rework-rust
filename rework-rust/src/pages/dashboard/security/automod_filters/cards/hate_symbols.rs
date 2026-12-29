//! The filter of the hate symbols.
use super::single_field_row;
use guild_automod::filter_changes::HATE_SYMBOLS;
use page_settings_cards::{Card, Config, Labels, Row, Tick, choice, listed};
use tools::writing::translated_texts::text;

const HATE_ACTIONS: Labels = &[
    ("DELETE_AND_WARN", "am_action_delete_warn"),
    ("DELETE_ONLY", "am_action_delete_silent"),
    ("TIMEOUT", "am_action_block_timeout"),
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

//! The buttons under the welcome message: each opens a link. The page saves them and the
//! bot sends them, both through here (`parseWelcomeButtons` of `welcomeAppearance.ts`).
use runique::prelude::{LazyLock, Regex, Serialize, serde_json::Value};

use base_writing::sent_values::{cut_text, length, text};

const MOST: usize = 5;
const LONGEST_LABEL: usize = 80;
const LONGEST_LINK: usize = 512;
const LONGEST_EMOJI: usize = 8;

static SERVER_EMOJI: LazyLock<Regex> = LazyLock::new(|| {
    Regex::new(r"^<a?:[0-9A-Za-z_]{2,32}:[0-9]{17,20}>$").expect("the pattern is valid")
});
static PICTOGRAM: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"\p{Extended_Pictographic}").expect("the pattern is valid"));
static LINK: LazyLock<Regex> =
    LazyLock::new(|| Regex::new(r"(?i)^https?://\S+$").expect("the pattern is valid"));

#[derive(Serialize)]
pub struct LinkButton {
    pub label: String,
    pub url: String,
    pub emoji: Option<String>,
}

/// Those of `sent` that can be sent, five at the most.
pub fn read(sent: &Value) -> Vec<LinkButton> {
    let buttons = sent.as_array().into_iter().flatten();
    buttons.filter_map(button).take(MOST).collect()
}

fn button(sent: &Value) -> Option<LinkButton> {
    let label = cut_text(sent["label"].as_str()?.trim(), LONGEST_LABEL);
    let url = sent["url"].as_str()?.trim();
    if label.is_empty() || !LINK.is_match(url) || length(url) > LONGEST_LINK {
        return None;
    }
    let emoji = Some(text(sent.get("emoji"))).filter(|emoji| {
        // One emoji, not a word that holds one.
        SERVER_EMOJI.is_match(emoji)
            || PICTOGRAM.is_match(emoji) && emoji.chars().count() <= LONGEST_EMOJI
    });
    Some(LinkButton {
        label: label.to_string(),
        url: url.to_string(),
        emoji: emoji.map(str::to_string),
    })
}

//! A panel as the page sent it, checked with the rules the bot applies when
//! it opens the threads. What is missing or wrong takes its usual value; what
//! can't be guessed refuses the panel.
mod buttons_and_questions;

use runique::serde_json::Value;

use crate::discord_id;
use base_writing::sent_values::{cut_text, length};

pub use buttons_and_questions::SLOWMODE_SECONDS;
pub(super) use buttons_and_questions::{Aim, MOST_BUTTONS, buttons_in, questions_in};

const LONGEST_NAME: usize = 80;

const LONGEST_TITLE: usize = 256;

const LONGEST_DESCRIPTION: usize = 2000;

const LONGEST_IMAGE_ADDRESS: usize = 500;

const USUAL_DESCRIPTION: &str = "Clique sur le bouton ci-dessous pour ouvrir un fil.";

const USUAL_COLOUR: &str = "#5865f2";

/// Why a panel is refused.
#[derive(Clone, Copy)]
pub(super) enum Wrong {
    NameMissing,
    TitleMissing,
    NoButton,
    TooManyButtons,
    ButtonLabelMissing,
    TooManyQuestions,
    QuestionLabelMissing,
    ForumChannelMissing,
    ImageAddress,
}

/// A checked panel: the columns of its line, and what its buttons aim at for
/// the channels to be checked.
pub(super) struct Panel {
    pub name: String,
    pub enabled: bool,
    pub title: String,
    pub description: String,
    pub colour: String,
    pub image_url: Option<String>,
    pub log_channel_id: Option<String>,
    /// As the bot reads them back.
    pub buttons: Value,
    pub aims: Vec<Aim>,
}

/// A text sent, trimmed and cut; empty for anything else.
fn text(sent: Option<&Value>, longest: usize) -> &str {
    cut_text(
        sent.and_then(Value::as_str).unwrap_or_default().trim(),
        longest,
    )
}

/// An `https` address without a space in it, `Err` for another text.
fn image_address(sent: Option<&Value>) -> Result<Option<String>, Wrong> {
    let address = sent.and_then(Value::as_str).unwrap_or_default().trim();
    if address.is_empty() {
        return Ok(None);
    }
    let after_scheme = address
        .get(..8)
        .filter(|scheme| scheme.eq_ignore_ascii_case("https://"))
        .map(|_| &address[8..]);
    let is_right = after_scheme
        .is_some_and(|rest| !rest.is_empty() && !rest.contains(char::is_whitespace))
        && length(address) <= LONGEST_IMAGE_ADDRESS;
    if is_right {
        Ok(Some(address.to_string()))
    } else {
        Err(Wrong::ImageAddress)
    }
}

fn colour(sent: Option<&Value>) -> String {
    let is_hex = |colour: &&str| {
        colour.strip_prefix('#').is_some_and(|digits| {
            digits.len() == 6 && digits.bytes().all(|byte| byte.is_ascii_hexdigit())
        })
    };
    let sent = sent.and_then(Value::as_str).filter(is_hex);
    sent.map_or_else(|| USUAL_COLOUR.to_string(), str::to_ascii_lowercase)
}

pub(super) fn panel_in(body: &Value) -> Result<Panel, Wrong> {
    let name = text(body.get("name"), LONGEST_NAME);
    if name.is_empty() {
        return Err(Wrong::NameMissing);
    }
    let title = text(body.get("title"), LONGEST_TITLE);
    if title.is_empty() {
        return Err(Wrong::TitleMissing);
    }
    let image_url = image_address(body.get("imageUrl"))?;

    let sent_buttons = body.get("buttons").and_then(Value::as_array);
    let sent_buttons = sent_buttons.map(Vec::as_slice).unwrap_or_default();
    let (buttons, aims) = buttons_in(sent_buttons)?;

    // An empty description is one: only a missing one takes the usual text.
    let description = match body.get("description").and_then(Value::as_str) {
        Some(description) => cut_text(description.trim(), LONGEST_DESCRIPTION),
        None => USUAL_DESCRIPTION,
    };
    Ok(Panel {
        name: name.to_string(),
        enabled: body.get("enabled") != Some(&Value::Bool(false)),
        title: title.to_string(),
        description: description.to_string(),
        colour: colour(body.get("color")),
        image_url,
        log_channel_id: discord_id(body.get("logChannelId")).map(str::to_string),
        buttons: Value::Array(buttons),
        aims,
    })
}

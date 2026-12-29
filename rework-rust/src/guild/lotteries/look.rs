//! The look a lottery stores for its announcement and its buttons, read again
//! as `@kotbo/shared` (`lottery/policy.ts`) reads it.
use runique::prelude::{Serialize, serde_json::Value};

use crate::stored::Wrong;
use base_writing::format::is_hex_color;
use base_writing::sent_values::length;

const LONGEST_BUTTON_LABEL: usize = 80;
const LONGEST_BUTTON_EMOJI: usize = 64;
const LONGEST_ADDRESS: usize = 500;
const BUTTON_STYLES: [&str; 4] = ["secondary", "primary", "success", "danger"];

/// Nothing, or an empty text.
fn is_blank(value: Option<&Value>) -> bool {
    match value {
        None | Some(Value::Null) => true,
        Some(Value::String(text)) => text.trim().is_empty(),
        Some(_) => false,
    }
}

/// A text of the look of a button: `Ok(None)` when there is none, `Err` when
/// it can't be used.
fn button_text(value: Option<&Value>, longest: usize) -> Result<Option<&str>, ()> {
    match value {
        None | Some(Value::Null) => Ok(None),
        Some(Value::String(text)) => {
            let text = text.trim();
            if length(text) > longest {
                return Err(());
            }
            Ok(Some(text).filter(|text| !text.is_empty()))
        }
        Some(_) => Err(()),
    }
}

/// The look given to a button, without what follows the usual one.
#[derive(Serialize)]
pub struct Button<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) label: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) emoji: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) style: Option<&'a str>,
}

/// The look `look` gives to a button, `None` when it follows the usual one.
pub(super) fn button(look: Option<&Value>) -> Result<Option<Button<'_>>, ()> {
    let look = match look {
        None | Some(Value::Null) => return Ok(None),
        Some(look) => look.as_object().ok_or(())?,
    };
    let style = match look.get("style") {
        None | Some(Value::Null) => None,
        Some(Value::String(style)) if style.is_empty() => None,
        Some(style) => {
            let style = style.as_str();
            Some(
                style
                    .filter(|style| BUTTON_STYLES.contains(style))
                    .ok_or(())?,
            )
        }
    };
    let button = Button {
        label: button_text(look.get("label"), LONGEST_BUTTON_LABEL)?,
        emoji: button_text(look.get("emoji"), LONGEST_BUTTON_EMOJI)?,
        style,
    };
    let is_usual = button.label.is_none() && button.emoji.is_none() && button.style.is_none();
    Ok((!is_usual).then_some(button))
}

/// The look of an announcement, without what follows the usual one.
#[derive(Default, Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Appearance<'a> {
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) embed_color: Option<String>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) image_url: Option<&'a str>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) mine_button: Option<Button<'a>>,
}

fn is_image_address(address: &str) -> bool {
    length(address) <= LONGEST_ADDRESS
        && reqwest::Url::parse(address).is_ok_and(|address| address.scheme() == "https")
}

/// The look the page gives an announcement: what is left empty follows the
/// usual one.
pub(super) fn checked_appearance(sent: &Value) -> Result<Appearance<'_>, Wrong> {
    if sent.is_null() {
        return Ok(Appearance::default());
    }
    let sent = sent.as_object().ok_or("lot_bad_appearance")?;
    let written = |key: &str| sent.get(key).filter(|value| !is_blank(Some(value)));
    let embed_color = match written("embedColor") {
        None => None,
        Some(color) => {
            let color = color.as_str().map(str::trim);
            let color = color.filter(|color| is_hex_color(color));
            Some(color.ok_or("lot_bad_embed_color")?.to_uppercase())
        }
    };
    let image_url = match written("imageUrl") {
        None => None,
        Some(address) => {
            let address = address.as_str().map(str::trim);
            let address = address.filter(|address| is_image_address(address));
            Some(address.ok_or("lot_bad_image_url")?)
        }
    };
    let mine_button = button(sent.get("mineButton")).map_err(|()| "lot_bad_mine_button")?;
    Ok(Appearance {
        embed_color,
        image_url,
        mine_button,
    })
}

/// The look of a lottery's announcement. It is read as a whole: one setting
/// that can't be used and none of them is.
pub(super) fn appearance(stored: &Value) -> Appearance<'_> {
    checked_appearance(stored).unwrap_or_default()
}

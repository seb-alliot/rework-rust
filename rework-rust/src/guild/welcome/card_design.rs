//! The drawing of a card of arrival, departure or boost, as the card editor sends it
//! and as the bot paints it (`packages/shared/src/welcomeCard.ts`).
use runique::prelude::serde_json::{Value, json};

use base_writing::sent_values::cut_text;

const WIDTH: f64 = 800.0;
const HEIGHT: f64 = 300.0;
const MOST_ELEMENTS: usize = 20;
const LONGEST_TEXT: usize = 100;
const LONGEST_ID: usize = 24;

/// The drawing `sent`, its numbers brought back within their bounds. `None` as soon as
/// one value can't be painted.
pub fn checked(sent: &Value) -> Option<Value> {
    let background = &sent["background"];
    let elements = sent["elements"].as_array()?;
    if elements.len() > MOST_ELEMENTS {
        return None;
    }
    let elements = elements
        .iter()
        .map(element)
        .collect::<Option<Vec<Value>>>()?;
    Some(json!({
        "background": { "from": color(&background["from"])?, "to": color(&background["to"])? },
        "imageOpacity": number(&sent["imageOpacity"], 0.0, 100.0)?,
        "border": color(&sent["border"])?,
        "glow": color(&sent["glow"])?,
        "elements": elements,
    }))
}

/// `x` and `y`: the middle of an avatar or a shape; of a text, its middle and its
/// baseline.
fn element(sent: &Value) -> Option<Value> {
    let within = |name: &str, least: f64, most: f64| number(&sent[name], least, most);
    let id = sent["id"].as_str().filter(|id| is_id(id))?;
    let (x, y) = (within("x", 0.0, WIDTH)?, within("y", 0.0, HEIGHT)?);
    Some(match sent["type"].as_str()? {
        "avatar" => json!({
            "id": id, "type": "avatar", "x": x, "y": y,
            "size": within("size", 24.0, HEIGHT)?,
            "radius": within("radius", 0.0, 50.0)?,
            "ring": color(&sent["ring"])?,
            "ringWidth": within("ringWidth", 0.0, 20.0)?,
        }),
        "text" => json!({
            "id": id, "type": "text", "x": x, "y": y,
            "size": within("size", 8.0, 96.0)?,
            "color": color(&sent["color"])?,
            "bold": sent["bold"] == true,
            "upper": sent["upper"] == true,
            "text": cut_text(sent["text"].as_str()?, LONGEST_TEXT),
        }),
        "rect" => json!({
            "id": id, "type": "rect", "x": x, "y": y,
            "width": within("width", 1.0, WIDTH)?,
            "height": within("height", 1.0, HEIGHT)?,
            "radius": within("radius", 0.0, HEIGHT / 2.0)?,
            "color": color(&sent["color"])?,
        }),
        _ => return None,
    })
}

fn is_id(id: &str) -> bool {
    let is_known = |letter: u8| letter.is_ascii_alphanumeric() || matches!(letter, b'_' | b'-');
    (1..=LONGEST_ID).contains(&id.len()) && id.bytes().all(is_known)
}

/// `#rrggbb` or `#rrggbbaa`.
fn color(sent: &Value) -> Option<String> {
    let digits = sent.as_str()?.strip_prefix('#')?;
    let is_color =
        matches!(digits.len(), 6 | 8) && digits.bytes().all(|digit| digit.is_ascii_hexdigit());
    is_color.then(|| format!("#{}", digits.to_ascii_lowercase()))
}

/// A whole number from `least` to `most`.
fn number(sent: &Value, least: f64, most: f64) -> Option<i64> {
    let number = sent.as_f64().filter(|number| number.is_finite())?;
    Some(number.clamp(least, most).round() as i64)
}

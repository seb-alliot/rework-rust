//! The offers, the prizes and the look a lottery stores, read again as
//! `@kotbo/shared` (`lottery/policy.ts`) reads them: what no longer passes
//! the checks sells or gives nothing, rather than the wrong thing.
use std::ops::RangeInclusive;

use runique::prelude::serde_json::{Map, Value, json};

use crate::common::sent_values::length;

const MOST_OFFERS: usize = 5;
const MOST_PRIZES: usize = 10;
const TICKETS: RangeInclusive<f64> = 1.0..=100.0;
const OFFER_COINS: RangeInclusive<f64> = 1.0..=1_000_000.0;
const PRIZE_COINS: RangeInclusive<f64> = 1.0..=10_000_000.0;
const QUANTITY: RangeInclusive<f64> = 1.0..=1000.0;
const LONGEST_OFFER_LABEL: usize = 60;
const LONGEST_PRIZE_LABEL: usize = 100;
const LONGEST_BUTTON_LABEL: usize = 80;
const LONGEST_BUTTON_EMOJI: usize = 64;
const LONGEST_ADDRESS: usize = 500;
const BUTTON_STYLES: [&str; 4] = ["secondary", "primary", "success", "danger"];

/// A whole number within `limits`, sent as a number.
fn whole_in(value: Option<&Value>, limits: &RangeInclusive<f64>) -> Option<Value> {
    let value = value?;
    let number = value.as_f64()?;
    (number.fract() == 0.0 && limits.contains(&number)).then(|| value.clone())
}

fn id_in(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).filter(|id| !id.is_empty())
}

/// A text within `longest`, trimmed; `None` when empty or too long.
fn label_in(value: Option<&Value>, longest: usize) -> Option<&str> {
    let label = value.and_then(Value::as_str)?.trim();
    (!label.is_empty() && length(label) <= longest).then_some(label)
}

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

/// The look given to a button, empty when it follows the usual one; `None`
/// when it can't be read.
fn button(look: Option<&Value>) -> Option<Map<String, Value>> {
    let mut button = Map::new();
    let look = match look {
        None | Some(Value::Null) => return Some(button),
        Some(look) => look.as_object()?,
    };
    let label = button_text(look.get("label"), LONGEST_BUTTON_LABEL).ok()?;
    let emoji = button_text(look.get("emoji"), LONGEST_BUTTON_EMOJI).ok()?;
    let style = match look.get("style") {
        None | Some(Value::Null) => None,
        Some(Value::String(style)) if style.is_empty() => None,
        Some(style) => Some(
            style
                .as_str()
                .filter(|style| BUTTON_STYLES.contains(style))?,
        ),
    };
    for (key, value) in [("label", label), ("emoji", emoji), ("style", style)] {
        if let Some(value) = value {
            button.insert(key.to_string(), json!(value));
        }
    }
    Some(button)
}

/// Why something of a lottery can't be used: the code the page knows it by.
pub(super) type Wrong = &'static str;

/// What an offer sells, and the look of its button.
type Offer = (Value, Map<String, Value>);

/// What an offer sells, without the look of its button.
fn terms(sent: &Value) -> Result<Value, Wrong> {
    let kind = sent.get("kind").and_then(Value::as_str).unwrap_or_default();
    if !["COINS", "ITEM", "FREE", "CUSTOM"].contains(&kind) {
        return Err("lot_bad_offer_kind");
    }
    let tickets = whole_in(sent.get("tickets"), &TICKETS).ok_or("lot_bad_offer_tickets")?;
    Ok(match kind {
        "COINS" => {
            let coins = whole_in(sent.get("coins"), &OFFER_COINS).ok_or("lot_bad_offer_coins")?;
            json!({ "kind": "COINS", "coins": coins, "tickets": tickets })
        }
        "ITEM" => {
            let item = id_in(sent.get("itemId")).ok_or("lot_bad_offer_item")?;
            let quantity = whole_in(sent.get("quantity"), &QUANTITY);
            let quantity = quantity.ok_or("lot_bad_offer_quantity")?;
            json!({ "kind": "ITEM", "itemId": item, "quantity": quantity, "tickets": tickets })
        }
        "CUSTOM" => {
            let label = label_in(sent.get("label"), LONGEST_OFFER_LABEL);
            let label = label.ok_or("lot_bad_offer_label")?;
            json!({ "kind": "CUSTOM", "label": label, "tickets": tickets })
        }
        _ => json!({ "kind": "FREE", "tickets": tickets }),
    })
}

/// An offer, the look of its button empty when it follows the usual one.
fn read_offer(sent: &Value) -> Result<Offer, Wrong> {
    let terms = terms(sent)?;
    let button = button(sent.get("button")).ok_or("lot_bad_offer_button")?;
    Ok((terms, button))
}

/// What a stored offer sells; `None` when it can't be read.
pub(super) fn offer_terms(stored: &Value) -> Option<Value> {
    read_offer(stored).ok().map(|(terms, _)| terms)
}

fn with_button((mut offer, button): Offer) -> Value {
    if !button.is_empty() {
        offer["button"] = Value::Object(button);
    }
    offer
}

/// An offer with the look of its button, when it has one of its own; `None`
/// when it can't be read.
pub(super) fn offer(stored: &Value) -> Option<Value> {
    read_offer(stored).ok().map(with_button)
}

/// The offers in the order of the buttons, none of them when one can't be
/// read, when two sell the same thing or when more than one is free.
fn read_offers(sent: &Value) -> Result<Vec<Offer>, Wrong> {
    let sent = sent.as_array().ok_or("lot_offers_not_array")?;
    if sent.len() > MOST_OFFERS {
        return Err("lot_too_many_offers");
    }
    let offers: Vec<Offer> = sent.iter().map(read_offer).collect::<Result<_, _>>()?;
    let is_twice = |at: usize| offers[..at].iter().any(|(terms, _)| *terms == offers[at].0);
    if (0..offers.len()).any(is_twice) {
        return Err("lot_duplicate_offer");
    }
    let free = offers.iter().filter(|(terms, _)| terms["kind"] == "FREE");
    if free.count() > 1 {
        return Err("lot_too_many_free_offers");
    }
    Ok(offers)
}

/// The offers the page sends, each with the look of its button.
pub(super) fn checked_offers(sent: &Value) -> Result<Vec<Value>, Wrong> {
    Ok(read_offers(sent)?.into_iter().map(with_button).collect())
}

/// What each offer of a lottery sells; nothing when they can't be read.
pub(super) fn offers(stored: &Value) -> Vec<Value> {
    let offers = read_offers(stored).unwrap_or_default();
    offers.into_iter().map(|(terms, _)| terms).collect()
}

/// The same offers, each with the look of its button.
pub(super) fn whole_offers(stored: &Value) -> Vec<Value> {
    checked_offers(stored).unwrap_or_default()
}

fn read_prize(sent: &Value) -> Result<Value, Wrong> {
    Ok(match sent.get("kind").and_then(Value::as_str) {
        Some("COINS") => {
            let coins = whole_in(sent.get("coins"), &PRIZE_COINS).ok_or("lot_bad_prize_coins")?;
            json!({ "kind": "COINS", "coins": coins })
        }
        Some("ITEM") => {
            let item = id_in(sent.get("itemId")).ok_or("lot_bad_prize_item")?;
            let quantity = whole_in(sent.get("quantity"), &QUANTITY);
            let quantity = quantity.ok_or("lot_bad_prize_quantity")?;
            json!({ "kind": "ITEM", "itemId": item, "quantity": quantity })
        }
        Some("ROLE") => {
            let role = id_in(sent.get("roleId")).ok_or("lot_bad_prize_role")?;
            json!({ "kind": "ROLE", "roleId": role })
        }
        Some("CUSTOM") => {
            let label = label_in(sent.get("label"), LONGEST_PRIZE_LABEL);
            let label = label.ok_or("lot_bad_prize_label")?;
            json!({ "kind": "CUSTOM", "label": label })
        }
        _ => return Err("lot_bad_prize_kind"),
    })
}

/// A prize, `None` when it can't be read.
pub(super) fn prize(stored: &Value) -> Option<Value> {
    read_prize(stored).ok()
}

/// The prizes the page sends, the first for the first drawn.
pub(super) fn checked_prizes(sent: &Value) -> Result<Vec<Value>, Wrong> {
    let sent = sent.as_array().ok_or("lot_prizes_not_array")?;
    if sent.len() > MOST_PRIZES {
        return Err("lot_too_many_prizes");
    }
    sent.iter().map(read_prize).collect()
}

/// The prizes of a lottery; nothing when one of them can't be read.
pub(super) fn prizes(stored: &Value) -> Vec<Value> {
    checked_prizes(stored).unwrap_or_default()
}

fn is_hex_color(text: &str) -> bool {
    text.len() == 7
        && text.starts_with('#')
        && text
            .bytes()
            .skip(1)
            .all(|letter| letter.is_ascii_hexdigit())
}

/// The look the page gives an announcement: what is left empty follows the
/// usual one.
pub(super) fn checked_appearance(sent: &Value) -> Result<Value, Wrong> {
    let mut look = Map::new();
    if sent.is_null() {
        return Ok(Value::Object(look));
    }
    let sent = sent.as_object().ok_or("lot_bad_appearance")?;
    let written = |key: &str| sent.get(key).filter(|value| !is_blank(Some(value)));
    if let Some(color) = written("embedColor") {
        let color = color.as_str().map(str::trim);
        let color = color.filter(|color| is_hex_color(color));
        let color = color.ok_or("lot_bad_embed_color")?.to_uppercase();
        look.insert("embedColor".to_string(), json!(color));
    }
    if let Some(address) = written("imageUrl") {
        let address = address.as_str().map(str::trim).filter(|address| {
            length(address) <= LONGEST_ADDRESS
                && reqwest::Url::parse(address).is_ok_and(|address| address.scheme() == "https")
        });
        let address = address.ok_or("lot_bad_image_url")?;
        look.insert("imageUrl".to_string(), json!(address));
    }
    let mine = button(sent.get("mineButton")).ok_or("lot_bad_mine_button")?;
    if !mine.is_empty() {
        look.insert("mineButton".to_string(), Value::Object(mine));
    }
    Ok(Value::Object(look))
}

/// The look of a lottery's announcement. It is read as a whole: one setting
/// that can't be used and none of them is.
pub(super) fn appearance(stored: &Value) -> Value {
    checked_appearance(stored).unwrap_or_else(|_| json!({}))
}

//! The offers and the prizes a lottery stores, read again as
//! `@kotbo/shared` (`lottery/policy.ts`) reads them: what no longer passes
//! the checks sells or gives nothing, rather than the wrong thing.
use std::ops::RangeInclusive;

use runique::prelude::{Serialize, serde_json::Value};

use crate::{
    formulaires::{MOST_OFFERS, MOST_PRIZES},
    look::{Button, button},
};
use base_writing::sent_values::length;

/// The kind of a prize the staff hands over itself, and of an offer paid outside Discord.
pub(super) const CUSTOM: &str = "CUSTOM";
/// The kind of the offer taken once by each member.
pub(super) const FREE: &str = "FREE";

const TICKETS: RangeInclusive<f64> = 1.0..=100.0;
const OFFER_COINS: RangeInclusive<f64> = 1.0..=1_000_000.0;
const PRIZE_COINS: RangeInclusive<f64> = 1.0..=10_000_000.0;
const QUANTITY: RangeInclusive<f64> = 1.0..=1000.0;
const LONGEST_OFFER_LABEL: usize = 60;
const LONGEST_PRIZE_LABEL: usize = 100;

/// A whole number within `limits`, sent as a number.
fn whole_in(value: Option<&Value>, limits: &RangeInclusive<f64>) -> Option<i64> {
    let number = value?.as_f64()?;
    (number.fract() == 0.0 && limits.contains(&number)).then_some(number as i64)
}

fn id_in(value: Option<&Value>) -> Option<&str> {
    value.and_then(Value::as_str).filter(|id| !id.is_empty())
}

/// A text within `longest`, trimmed; `None` when empty or too long.
fn label_in(value: Option<&Value>, longest: usize) -> Option<&str> {
    let label = value.and_then(Value::as_str)?.trim();
    (!label.is_empty() && length(label) <= longest).then_some(label)
}

/// Why something of a lottery can't be used: the code the page knows it by.
pub(super) type Wrong = &'static str;

/// What an offer sells, without the look of its button.
#[derive(PartialEq, Serialize)]
#[serde(
    tag = "kind",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum Terms<'a> {
    Coins {
        coins: i64,
        tickets: i64,
    },
    Item {
        item_id: &'a str,
        quantity: i64,
        tickets: i64,
    },
    Free {
        tickets: i64,
    },
    Custom {
        label: &'a str,
        tickets: i64,
    },
}

impl Terms<'_> {
    /// What is paid with, as it is kept beside each purchase.
    pub(super) fn kind(&self) -> &'static str {
        match self {
            Self::Coins { .. } => "COINS",
            Self::Item { .. } => "ITEM",
            Self::Free { .. } => FREE,
            Self::Custom { .. } => CUSTOM,
        }
    }

    /// How many tickets it gives, a hundred at the most.
    pub(super) fn tickets(&self) -> i32 {
        let (Self::Coins { tickets, .. }
        | Self::Item { tickets, .. }
        | Self::Free { tickets }
        | Self::Custom { tickets, .. }) = self;
        i32::try_from(*tickets).unwrap_or(i32::MAX)
    }
}

/// An offer, with the look of its button when it has one of its own.
#[derive(Serialize)]
pub struct Offer<'a> {
    #[serde(flatten)]
    pub(super) terms: Terms<'a>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub(super) button: Option<Button<'a>>,
}

fn terms(sent: &Value) -> Result<Terms<'_>, Wrong> {
    let kind = sent.get("kind").and_then(Value::as_str).unwrap_or_default();
    if !["COINS", "ITEM", "FREE", "CUSTOM"].contains(&kind) {
        return Err("lot_bad_offer_kind");
    }
    let tickets = whole_in(sent.get("tickets"), &TICKETS).ok_or("lot_bad_offer_tickets")?;
    Ok(match kind {
        "COINS" => {
            let coins = whole_in(sent.get("coins"), &OFFER_COINS).ok_or("lot_bad_offer_coins")?;
            Terms::Coins { coins, tickets }
        }
        "ITEM" => {
            let item_id = id_in(sent.get("itemId")).ok_or("lot_bad_offer_item")?;
            let quantity = whole_in(sent.get("quantity"), &QUANTITY);
            Terms::Item {
                item_id,
                quantity: quantity.ok_or("lot_bad_offer_quantity")?,
                tickets,
            }
        }
        "CUSTOM" => {
            let label = label_in(sent.get("label"), LONGEST_OFFER_LABEL);
            let label = label.ok_or("lot_bad_offer_label")?;
            Terms::Custom { label, tickets }
        }
        _ => Terms::Free { tickets },
    })
}

fn read_offer(sent: &Value) -> Result<Offer<'_>, Wrong> {
    let terms = terms(sent)?;
    let button = button(sent.get("button")).map_err(|()| "lot_bad_offer_button")?;
    Ok(Offer { terms, button })
}

/// An offer, `None` when it can't be read.
pub(super) fn offer(stored: &Value) -> Option<Offer<'_>> {
    read_offer(stored).ok()
}

/// The offers in the order of the buttons, none of them when one can't be
/// read, when two sell the same thing or when more than one is free.
pub(super) fn checked_offers(sent: &Value) -> Result<Vec<Offer<'_>>, Wrong> {
    let sent = sent.as_array().ok_or("lot_offers_not_array")?;
    if sent.len() > MOST_OFFERS {
        return Err("lot_too_many_offers");
    }
    let offers: Vec<Offer<'_>> = sent.iter().map(read_offer).collect::<Result<_, _>>()?;
    let mut before = offers.iter().enumerate();
    if before.any(|(at, offer)| offers[..at].iter().any(|known| known.terms == offer.terms)) {
        return Err("lot_duplicate_offer");
    }
    let is_free = |offer: &&Offer<'_>| matches!(offer.terms, Terms::Free { .. });
    if offers.iter().filter(is_free).count() > 1 {
        return Err("lot_too_many_free_offers");
    }
    Ok(offers)
}

/// Whether both sell the same, in the same order: only the look of the buttons differs.
pub(super) fn sell_the_same(some: &[Offer<'_>], others: &[Offer<'_>]) -> bool {
    some.len() == others.len()
        && some
            .iter()
            .zip(others)
            .all(|(one, other)| one.terms == other.terms)
}

/// The offers of a lottery; nothing when they can't be read.
pub(super) fn offers(stored: &Value) -> Vec<Offer<'_>> {
    checked_offers(stored).unwrap_or_default()
}

/// What a lottery gives to a winner.
#[derive(Serialize)]
#[serde(
    tag = "kind",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum Prize<'a> {
    Coins { coins: i64 },
    Item { item_id: &'a str, quantity: i64 },
    Role { role_id: &'a str },
    Custom { label: &'a str },
}

fn read_prize(sent: &Value) -> Result<Prize<'_>, Wrong> {
    Ok(match sent.get("kind").and_then(Value::as_str) {
        Some("COINS") => {
            let coins = whole_in(sent.get("coins"), &PRIZE_COINS).ok_or("lot_bad_prize_coins")?;
            Prize::Coins { coins }
        }
        Some("ITEM") => {
            let item_id = id_in(sent.get("itemId")).ok_or("lot_bad_prize_item")?;
            let quantity = whole_in(sent.get("quantity"), &QUANTITY);
            let quantity = quantity.ok_or("lot_bad_prize_quantity")?;
            Prize::Item { item_id, quantity }
        }
        Some("ROLE") => {
            let role_id = id_in(sent.get("roleId")).ok_or("lot_bad_prize_role")?;
            Prize::Role { role_id }
        }
        Some("CUSTOM") => {
            let label = label_in(sent.get("label"), LONGEST_PRIZE_LABEL);
            let label = label.ok_or("lot_bad_prize_label")?;
            Prize::Custom { label }
        }
        _ => return Err("lot_bad_prize_kind"),
    })
}

impl Prize<'_> {
    /// What it is, as it is kept beside each winner.
    pub(super) fn kind(&self) -> &'static str {
        match self {
            Self::Coins { .. } => "COINS",
            Self::Item { .. } => "ITEM",
            Self::Role { .. } => "ROLE",
            Self::Custom { .. } => CUSTOM,
        }
    }
}

/// A prize, `None` when it can't be read.
pub(super) fn prize(stored: &Value) -> Option<Prize<'_>> {
    read_prize(stored).ok()
}

/// The prizes the page sends, the first for the first drawn.
pub(super) fn checked_prizes(sent: &Value) -> Result<Vec<Prize<'_>>, Wrong> {
    let sent = sent.as_array().ok_or("lot_prizes_not_array")?;
    if sent.len() > MOST_PRIZES {
        return Err("lot_too_many_prizes");
    }
    sent.iter().map(read_prize).collect()
}

/// The prizes of a lottery; nothing when one of them can't be read.
pub(super) fn prizes(stored: &Value) -> Vec<Prize<'_>> {
    checked_prizes(stored).unwrap_or_default()
}

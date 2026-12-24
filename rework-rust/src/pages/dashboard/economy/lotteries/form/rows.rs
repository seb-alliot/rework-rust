//! The offers and the prizes of the form.
use runique::prelude::*;

use crate::{
    answer::{ButtonLook, Item, Offer, Price, Prize},
    labels::Labels,
};
use form_shared::page_form::line_start;
use guild_lotteries::formulaires::{OFFERS, PRIZES};
use pages_core::dashboard::shared::{
    forms::form_choices::Choice,
    writing::translated_texts::{text, text_with},
};

/// A kind of offer or prize that can be added.
#[derive(Clone, Serialize)]
pub struct Kind {
    pub(super) id: &'static str,
    pub(super) name: String,
    icon: &'static str,
    hint: String,
    /// Its line in the preview, `{coins}` being the field of that name.
    reads: String,
    /// The color of its button when none is picked.
    usual_style: &'static str,
}

/// As `components/lotteries/form_rows.html` takes it. What doesn't go with the kind is
/// empty, unless another kind was picked: its fields keep what they held.
#[derive(Default, Serialize)]
pub struct OfferRow {
    at: usize,
    /// What the names of its fields start with.
    start: String,
    kind: &'static str,
    /// The whole offer in words.
    label: String,
    pub(super) tickets: i64,
    button: ButtonLook,
    coins: Option<i64>,
    item_id: String,
    pub(super) quantity: Option<i64>,
    pub(super) name: String,
}

/// The same for a prize.
#[derive(Default, Serialize)]
pub struct PrizeRow {
    at: usize,
    start: String,
    kind: &'static str,
    label: String,
    coins: Option<i64>,
    item_id: String,
    pub(super) quantity: Option<i64>,
    role_id: String,
    pub(super) name: String,
}

fn number_in(written: &str) -> Option<i64> {
    written.parse().ok()
}

impl OfferRow {
    /// The line `at` as the form holds it, `field` being what is written in each.
    pub fn sent<'a>(at: usize, kind: &Kind, field: impl Fn(&str) -> &'a str) -> Self {
        Self {
            at,
            start: line_start("", OFFERS, at),
            kind: kind.id,
            label: String::new(),
            tickets: number_in(field("tickets")).unwrap_or(1),
            button: ButtonLook {
                label: field("button.label").to_owned(),
                emoji: field("button.emoji").to_owned(),
                style: field("button.style").to_owned(),
            },
            coins: number_in(field("coins")),
            item_id: field("itemId").to_owned(),
            quantity: number_in(field("quantity")),
            name: field("label").to_owned(),
        }
    }

    pub(super) fn of(at: usize, offer: &Offer, labels: &Labels) -> Self {
        let row = Self {
            at,
            start: line_start("", OFFERS, at),
            label: labels.offer(offer),
            tickets: offer.tickets,
            button: offer.button.clone().unwrap_or_default(),
            ..Self::default()
        };
        match offer.price.clone() {
            Price::Coins { coins } => Self {
                kind: "COINS",
                coins: Some(coins),
                ..row
            },
            Price::Item { item_id, quantity } => Self {
                kind: "ITEM",
                item_id,
                quantity: Some(quantity),
                ..row
            },
            Price::Free => Self {
                kind: "FREE",
                ..row
            },
            Price::Custom { label } => Self {
                kind: "CUSTOM",
                name: label,
                ..row
            },
        }
    }
}

impl PrizeRow {
    /// As `OfferRow::sent`.
    pub fn sent<'a>(at: usize, kind: &Kind, field: impl Fn(&str) -> &'a str) -> Self {
        Self {
            at,
            start: line_start("", PRIZES, at),
            kind: kind.id,
            label: String::new(),
            coins: number_in(field("coins")),
            item_id: field("itemId").to_owned(),
            quantity: number_in(field("quantity")),
            role_id: field("roleId").to_owned(),
            name: field("label").to_owned(),
        }
    }

    pub(super) fn of(at: usize, prize: &Prize, labels: &Labels) -> Self {
        let row = Self {
            at,
            start: line_start("", PRIZES, at),
            label: labels.prize(prize),
            ..Self::default()
        };
        match prize.clone() {
            Prize::Coins { coins } => Self {
                kind: "COINS",
                coins: Some(coins),
                ..row
            },
            Prize::Item { item_id, quantity } => Self {
                kind: "ITEM",
                item_id,
                quantity: Some(quantity),
                ..row
            },
            Prize::Role { role_id } => Self {
                kind: "ROLE",
                role_id,
                ..row
            },
            Prize::Custom { label } => Self {
                kind: "CUSTOM",
                name: label,
                ..row
            },
        }
    }
}

pub(super) fn offer_kinds(labels: &Labels) -> Vec<Kind> {
    let sold_for = |cost: String| {
        text_with(
            "lot_offer_value",
            &[("tickets", "{tickets}"), ("cost", &cost)],
        )
    };
    vec![
        Kind {
            id: "COINS",
            name: labels.currency.clone(),
            icon: "coins",
            hint: String::new(),
            reads: sold_for(labels.coins_written("{coins}")),
            usual_style: "primary",
        },
        Kind {
            id: "ITEM",
            name: text("lot_kind_item"),
            icon: "package",
            hint: String::new(),
            reads: sold_for(item_reads()),
            usual_style: "primary",
        },
        Kind {
            id: "FREE",
            name: text("lot_kind_free"),
            icon: "gift",
            hint: text("lot_free_hint"),
            reads: text("lot_offer_free_value"),
            usual_style: "success",
        },
        Kind {
            id: "CUSTOM",
            name: text("lot_kind_ticket_custom"),
            icon: "ticket",
            hint: text("lot_ticket_custom_hint"),
            reads: sold_for("{label}".to_owned()),
            usual_style: "primary",
        },
    ]
}

pub(super) fn prize_kinds(labels: &Labels) -> Vec<Kind> {
    let kind = |id, name, icon, hint, reads| Kind {
        id,
        name,
        icon,
        hint,
        reads,
        usual_style: "",
    };
    vec![
        kind(
            "COINS",
            labels.currency.clone(),
            "coins",
            String::new(),
            labels.coins_written("{coins}"),
        ),
        kind(
            "ITEM",
            text("lot_kind_item"),
            "package",
            String::new(),
            item_reads(),
        ),
        kind(
            "ROLE",
            text("lot_kind_role"),
            "shield",
            String::new(),
            "{roleId}".to_owned(),
        ),
        kind(
            "CUSTOM",
            text("lot_kind_custom"),
            "award",
            text("lot_custom_hint"),
            "{label}".to_owned(),
        ),
    ]
}

fn item_reads() -> String {
    text_with(
        "lot_item_quantity",
        &[("quantity", "{quantity}"), ("item", "{itemId}")],
    )
}

/// The items of the server, with those of the lottery that are gone.
pub(super) fn items(items: &[Item], offers: &[Offer], prizes: &[Prize]) -> Vec<Choice> {
    let mut choices: Vec<_> = items
        .iter()
        .map(|item| Choice {
            id: item.id.clone(),
            name: item.label(),
        })
        .collect();
    let sold = offers.iter().filter_map(|offer| match &offer.price {
        Price::Item { item_id, .. } => Some(item_id),
        _ => None,
    });
    let won = prizes.iter().filter_map(|prize| match prize {
        Prize::Item { item_id, .. } => Some(item_id),
        _ => None,
    });
    for id in sold.chain(won) {
        if !choices.iter().any(|choice| choice.id == *id) {
            choices.push(Choice {
                id: id.clone(),
                name: text("lot_item_deleted"),
            });
        }
    }
    choices
}

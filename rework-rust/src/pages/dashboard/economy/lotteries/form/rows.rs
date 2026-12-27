//! The offers and the prizes of the form.
use runique::prelude::*;
use std::borrow::Cow;

use super::choices::Named;
use crate::{
    answer::{ButtonLook, Item, Offer, Price, Prize},
    labels::Labels,
};
use form_shared::page_form::line_start;
use guild_lotteries::formulaires::{OFFERS, PRIZES};
use tools::writing::translated_texts::{text, text_with};

/// A kind of offer or prize that can be added.
#[derive(Serialize)]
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

/// What is empty keeps the bot's own look.
#[derive(Default, Serialize)]
pub(super) struct Button<'a> {
    label: &'a str,
    emoji: &'a str,
    style: &'a str,
}

impl<'a> Button<'a> {
    pub(super) fn of(saved: Option<&'a ButtonLook>) -> Self {
        saved.map_or_else(Self::default, |look| Self {
            label: &look.label,
            emoji: &look.emoji,
            style: &look.style,
        })
    }
}

/// As `components/lotteries/form_rows.html` takes it. What doesn't go with the kind is
/// empty, unless another kind was picked: its fields keep what they held.
#[derive(Default, Serialize)]
pub struct OfferRow<'a> {
    at: usize,
    /// What the names of its fields start with.
    start: String,
    kind: &'static str,
    /// The whole offer in words.
    label: String,
    tickets: i64,
    button: Button<'a>,
    coins: Option<i64>,
    item_id: &'a str,
    quantity: Option<i64>,
    name: &'a str,
}

/// The same for a prize.
#[derive(Default, Serialize)]
pub struct PrizeRow<'a> {
    at: usize,
    start: String,
    kind: &'static str,
    label: String,
    coins: Option<i64>,
    item_id: &'a str,
    quantity: Option<i64>,
    role_id: &'a str,
    name: &'a str,
}

fn number_in(written: &str) -> Option<i64> {
    written.parse().ok()
}

impl<'a> OfferRow<'a> {
    /// The line `at` as the form holds it, `field` being what is written in each.
    pub fn sent(at: usize, kind: &Kind, field: impl Fn(&str) -> &'a str) -> Self {
        Self {
            at,
            start: line_start("", OFFERS, at),
            kind: kind.id,
            label: String::new(),
            tickets: number_in(field("tickets")).unwrap_or(1),
            button: Button {
                label: field("button.label"),
                emoji: field("button.emoji"),
                style: field("button.style"),
            },
            coins: number_in(field("coins")),
            item_id: field("itemId"),
            quantity: number_in(field("quantity")),
            name: field("label"),
        }
    }

    pub(super) fn of(at: usize, offer: &'a Offer, labels: &Labels) -> Self {
        let row = Self {
            at,
            start: line_start("", OFFERS, at),
            label: labels.offer(offer),
            tickets: offer.tickets,
            button: Button::of(offer.button.as_ref()),
            ..Self::default()
        };
        match &offer.price {
            Price::Coins { coins } => Self {
                kind: "COINS",
                coins: Some(*coins),
                ..row
            },
            Price::Item { item_id, quantity } => Self {
                kind: "ITEM",
                item_id,
                quantity: Some(*quantity),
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

impl<'a> PrizeRow<'a> {
    /// As `OfferRow::sent`.
    pub fn sent(at: usize, kind: &Kind, field: impl Fn(&str) -> &'a str) -> Self {
        Self {
            at,
            start: line_start("", PRIZES, at),
            kind: kind.id,
            label: String::new(),
            coins: number_in(field("coins")),
            item_id: field("itemId"),
            quantity: number_in(field("quantity")),
            role_id: field("roleId"),
            name: field("label"),
        }
    }

    pub(super) fn of(at: usize, prize: &'a Prize, labels: &Labels) -> Self {
        let row = Self {
            at,
            start: line_start("", PRIZES, at),
            label: labels.prize(prize),
            ..Self::default()
        };
        match prize {
            Prize::Coins { coins } => Self {
                kind: "COINS",
                coins: Some(*coins),
                ..row
            },
            Prize::Item { item_id, quantity } => Self {
                kind: "ITEM",
                item_id,
                quantity: Some(*quantity),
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

pub(super) fn offer_kinds(labels: &Labels) -> [Kind; 4] {
    let sold_for = |cost: String| {
        text_with(
            "lot_offer_value",
            &[("tickets", "{tickets}"), ("cost", &cost)],
        )
    };
    [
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

pub(super) fn prize_kinds(labels: &Labels) -> [Kind; 4] {
    let kind = |id, name, icon, hint, reads| Kind {
        id,
        name,
        icon,
        hint,
        reads,
        usual_style: "",
    };
    [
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

/// The items of the server, with those `held` by the lottery that are gone.
pub(super) fn items<'a>(items: &'a [Item], held: impl Iterator<Item = &'a str>) -> Vec<Named<'a>> {
    let mut choices: Vec<_> = items
        .iter()
        .map(|item| Named {
            id: &item.id,
            name: item.label().into(),
        })
        .collect();
    for id in held {
        if !choices.iter().any(|choice| choice.id == id) {
            choices.push(Named {
                id,
                name: Cow::Owned(text("lot_item_deleted")),
            });
        }
    }
    choices
}

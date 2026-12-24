//! What a lottery may hold, and what its rules say.
use std::collections::BTreeMap;

use runique::prelude::*;

use crate::answer::{LONGEST, SHORTEST};
use guild_lotteries::formulaires::{MOST_OFFERS, MOST_PRIZES};
use pages_core::dashboard::shared::writing::translated_texts::{number, text, text_with};

/// The bot's own limits.
#[derive(Serialize)]
pub(super) struct Limits {
    pub(super) title: u32,
    pub(super) description: u32,
    pub(super) offers: usize,
    pub(super) prizes: usize,
    pub(super) tickets: i64,
    pub(super) price: i64,
    prize: i64,
    quantity: i64,
    offer_name: u32,
    prize_name: u32,
    per_member: i64,
    in_total: i64,
    pub(super) image_url: u32,
    button_label: u32,
    button_emoji: u32,
}

pub(super) const LIMITS: Limits = Limits {
    title: 80,
    description: 1000,
    offers: MOST_OFFERS,
    prizes: MOST_PRIZES,
    tickets: 100,
    price: 1_000_000,
    prize: 10_000_000,
    quantity: 1000,
    offer_name: 60,
    prize_name: 100,
    per_member: 10_000,
    in_total: 1_000_000,
    image_url: 500,
    button_label: 80,
    button_emoji: 64,
};

const MOST_REQUIRED_ROLES: usize = 10;

/// What to say of a field the bot would refuse, and the limits only
/// `lottery_form.js` checks.
#[derive(Serialize)]
pub(super) struct Rules {
    pub(super) title: String,
    in_total: String,
    per_member: String,
    pub(super) image_url: String,
    offer_coins: String,
    offer_item: String,
    offer_label: String,
    offer_tickets: String,
    prize_coins: String,
    prize_item: String,
    prize_label: String,
    prize_role: String,
    quantity: String,

    /// In minutes from now.
    shortest: i64,
    longest: i64,
    bad_date: String,
    too_soon: String,
    too_far: String,
    most_roles: usize,
    too_many_roles: String,
    twice: String,
    two_free: String,
    too_many_offers: String,
    too_many_prizes: String,
    /// Said under a role the bot can't give, by its id. The form is sent all the same.
    refused_roles: BTreeMap<String, String>,
    /// The button of an offer that isn't written yet.
    unnamed_button: String,
}

impl Rules {
    pub(super) fn written(refused_roles: BTreeMap<String, String>) -> Self {
        let up_to = |name: &str, max: i64| text_with(name, &[("max", &number(max))]);
        Self {
            title: up_to("lot_error_title", LIMITS.title.into()),
            in_total: up_to("lot_error_max_total", LIMITS.in_total),
            per_member: up_to("lot_error_max_tickets", LIMITS.per_member),
            image_url: text("lot_error_image_url"),
            offer_coins: up_to("lot_error_offer_coins", LIMITS.price),
            offer_item: text("lot_error_offer_item"),
            offer_label: up_to("lot_error_offer_label", LIMITS.offer_name.into()),
            offer_tickets: up_to("lot_error_offer_tickets", LIMITS.tickets),
            prize_coins: up_to("lot_error_prize_coins", LIMITS.prize),
            prize_item: text("lot_error_prize_item"),
            prize_label: up_to("lot_error_prize_label", LIMITS.prize_name.into()),
            prize_role: text("lot_error_prize_role"),
            quantity: up_to("lot_error_quantity", LIMITS.quantity),
            shortest: SHORTEST.num_minutes(),
            longest: LONGEST.num_minutes(),
            bad_date: text("lot_error_end_date"),
            too_soon: text_with(
                "lot_error_end_too_soon",
                &[("min", &SHORTEST.num_minutes().to_string())],
            ),
            too_far: text_with(
                "lot_error_end_too_far",
                &[("days", &LONGEST.num_days().to_string())],
            ),
            most_roles: MOST_REQUIRED_ROLES,
            too_many_roles: text_with(
                "lot_error_required_roles",
                &[("max", &MOST_REQUIRED_ROLES.to_string())],
            ),
            twice: text("lot_error_offer_duplicate"),
            two_free: text("lot_error_offers_free"),
            too_many_offers: up_to("lot_error_offers_too_many", MOST_OFFERS as i64),
            too_many_prizes: up_to("lot_error_prizes_too_many", MOST_PRIZES as i64),
            refused_roles,
            unnamed_button: text("reaction_roles_preview_button_default"),
        }
    }
}

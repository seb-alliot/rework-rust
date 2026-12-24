//! The shop of the server: what it sells, its codes, its orders and its
//! settings.
mod bot_answers;
mod forms;
mod rows;

use chrono_tz::Tz;
use runique::prelude::*;

use super::Known;
use bot_answers::Answer;
use forms::{CodeForm, OfferForm, SettingsForm};
use guild_core::access::Own;
use guild_economy::shop::overview;
use pages_core::dashboard::shared::{
    answers::route_answers::read_answer,
    writing::translated_texts::{text, text_with},
};
use rows::{CodeRow, OfferRow, OrderRow, PendingRow};

/// What the bot refuses, by the code it answers.
const REASONS: [(&str, &str); 19] = [
    ("code_taken", "ste_err_code_taken"),
    ("delivery_failed", "ste_err_delivery_failed"),
    ("forbidden", "ste_err_forbidden"),
    ("invalid_code", "ste_err_invalid_code"),
    ("invalid_discount", "ste_err_invalid_discount"),
    ("invalid_duration", "ste_shop_err_duration"),
    ("invalid_kind", "ste_err_invalid"),
    ("invalid_price", "ste_shop_err_price"),
    ("invalid_quantity", "ste_shop_err_quantity"),
    ("item_missing", "ste_err_item_missing"),
    ("item_required", "ste_shop_err_item"),
    ("name_required", "ste_shop_err_name"),
    ("offer_missing", "ste_err_offer_missing"),
    ("order_decided", "ste_err_order_decided"),
    ("order_missing", "ste_err_order_decided"),
    ("role_required", "ste_shop_err_role"),
    ("role_unmanageable", "ste_err_role_unmanageable"),
    ("too_many_codes", "ste_err_too_many_codes"),
    ("too_many_offers", "ste_err_too_many_offers"),
];

/// What a refusal says, which our routes and the bot name by a code.
pub fn explained(refusal: &str) -> String {
    let known = REASONS.iter().find(|(code, _)| *code == refusal);
    known.map_or_else(|| refusal.to_owned(), |(_, name)| text(name))
}

#[derive(Serialize)]
pub struct ShopTab {
    pending_title: String,
    pending: Vec<PendingRow>,
    offers: Vec<OfferRow>,
    codes: Vec<CodeRow>,
    recent: Vec<OrderRow>,
    new_offer: String,
    new_code: String,
    settings: SettingsForm,
    offer_form: Option<OfferForm>,
    code_form: Option<CodeForm>,
}

/// What the lines of the shop are written with.
struct Reader<'a> {
    answer: &'a Answer,
    address: &'a str,
    zone: Tz,
}

impl ShopTab {
    /// `None` when it can't be read.
    pub async fn of(known: &Known<'_>, zone: Tz) -> Option<Self> {
        let guild_id = known.visit.guild_id();
        let answer = read_answer::<Answer>(overview::read(
            known.visit.engine(),
            Own(known.visit.member.clone()),
        ))
        .await?;
        let reader = Reader {
            answer: &answer,
            address: known.address,
            zone,
        };
        let offer = known.asked.offer.as_deref();
        let code = known.asked.code.as_deref();
        let edited_offer = offer.and_then(|id| answer.offers.iter().find(|offer| offer.id == id));
        let edited_code = code.and_then(|id| answer.codes.iter().find(|code| code.id == id));
        Some(Self {
            pending_title: text_with(
                "ste_shop_pending_title",
                &[("count", &answer.pending.len().to_string())],
            ),
            pending: answer
                .pending
                .iter()
                .map(|order| reader.pending(order))
                .collect(),
            offers: (0..answer.offers.len())
                .map(|index| reader.offer(index))
                .collect(),
            codes: answer.codes.iter().map(|code| reader.code(code)).collect(),
            recent: answer
                .recent
                .iter()
                .map(|order| reader.order(order))
                .collect(),
            new_offer: format!("{}?offer=new", known.address),
            new_code: format!("{}?code=new", known.address),
            settings: reader.settings(guild_id),
            offer_form: (offer == Some("new") || edited_offer.is_some())
                .then(|| reader.offer_form(edited_offer)),
            code_form: (code == Some("new") || edited_code.is_some())
                .then(|| reader.code_form(edited_code)),
        })
    }
}

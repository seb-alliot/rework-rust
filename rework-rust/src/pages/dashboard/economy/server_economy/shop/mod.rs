//! The shop of the server: what it sells, its codes, its orders and its
//! settings.
mod bot_answers;
mod forms;
mod rows;

use runique::chrono_tz::Tz;
use runique::prelude::*;

use super::Known;
pub use bot_answers::Answer;
use bot_answers::{Currency, Item, Role};
use dashboard_frame::visit::member_visit::Visit;
use forms::{CodeForm, OfferForm, SettingsForm};
use guild_core::access::Own;
use guild_economy::shop::overview;
use rows::{CodeRow, OfferRow, OrderRow, PendingRow};
use tools::{
    answers::route_answers::read_answer,
    writing::translated_texts::{text, text_with, without_custom_emoji},
};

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
pub struct ShopTab<'a> {
    pending_title: String,
    pending: Vec<PendingRow<'a>>,
    offers: Vec<OfferRow<'a>>,
    codes: Vec<CodeRow<'a>>,
    recent: Vec<OrderRow>,
    new_offer: String,
    new_code: String,
    settings: SettingsForm<'a>,
    offer_form: Option<OfferForm<'a>>,
    code_form: Option<CodeForm<'a>>,
}

/// What the lines of the shop are written with.
struct Reader<'a> {
    answer: &'a Answer,
    address: &'a str,
    zone: Tz,
    /// What follows a price.
    currency: String,
    roles: HashMap<&'a str, &'a Role>,
    items: HashMap<&'a str, &'a Item>,
}

impl<'a> Reader<'a> {
    fn of(answer: &'a Answer, address: &'a str, zone: Tz) -> Self {
        let Currency { name, emoji } = &answer.currency;
        let roles = answer.roles.iter();
        let items = answer.items.iter();
        Self {
            answer,
            address,
            zone,
            currency: format!("{} {name}", without_custom_emoji(emoji)),
            roles: roles.map(|role| (role.id.as_str(), role)).collect(),
            items: items.map(|item| (item.id.as_str(), item)).collect(),
        }
    }
}

/// What this tab reads; `None` when it can't be.
pub async fn read(visit: &Visit) -> Option<Answer> {
    read_answer(overview::read(visit.engine(), Own(visit.member.clone()))).await
}

impl<'a> ShopTab<'a> {
    pub fn of(known: &Known<'a>, answer: &'a Answer, zone: Tz) -> Self {
        let reader = Reader::of(answer, known.address, zone);
        let offer = known.asked.offer.as_deref();
        let code = known.asked.code.as_deref();
        let edited_offer = offer.and_then(|id| answer.offers.iter().find(|offer| offer.id == id));
        let edited_code = code.and_then(|id| answer.codes.iter().find(|code| code.id == id));
        Self {
            pending_title: text_with(
                "ste_shop_pending_title",
                &[("count", &answer.pending.len().to_string())],
            ),
            pending: answer
                .pending
                .iter()
                .map(|order| reader.pending(order))
                .collect(),
            offers: answer
                .offers
                .iter()
                .map(|offer| reader.offer(offer))
                .collect(),
            codes: answer.codes.iter().map(|code| reader.code(code)).collect(),
            recent: answer
                .recent
                .iter()
                .map(|order| reader.order(order))
                .collect(),
            new_offer: format!("{}?offer=new", known.address),
            new_code: format!("{}?code=new", known.address),
            settings: reader.settings(known.visit.guild_id()),
            offer_form: (offer == Some("new") || edited_offer.is_some())
                .then(|| reader.offer_form(edited_offer)),
            code_form: (code == Some("new") || edited_code.is_some())
                .then(|| reader.code_form(edited_code)),
        }
    }
}

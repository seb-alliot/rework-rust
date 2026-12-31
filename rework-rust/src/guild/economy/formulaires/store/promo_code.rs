//! A code that lowers a price: `/economy/boutique/codes/save/{code_id}`,
//! `POST /api/shop-admin/{guild_id}/codes` and its `PATCH` of a code
//! (`guild::economy::shop::promo_codes`). These routes refuse with codes the page translates.
use runique::prelude::{serde_json::Value, *};

use crate::formulaires::MOST_OFFERS;
use base_writing::sent_values::{date, number};
use entities_games::shop_promo_code::{self, ActiveModel, Model};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Number, SeveralIfShown, Words, WordsOrNull},
    describe,
};

const MOST_PERCENT: f64 = 100.0;
/// The highest price of an offer, hence the highest amount taken off.
const HIGHEST_AMOUNT: f64 = 100_000_000.0;
const LONGEST_CODE: usize = 32;

/// A code is turned on and off from its line: `enabled` has no field here.
#[form(schema = shop_promo_code, fields = [code, max_uses])]
pub struct PromoCode;

/// `value` goes in `percent_off` or in `amount_off`: `mode` says which, `percent` or
/// `amount`. `expiresAt` is the last day of the code.
impl PageForm for PromoCode {
    const NAME: &'static str = "code_details";
    const FIELDS: &'static [Field] = &[
        ("code", Words),
        ("mode", Words),
        ("value", Number),
        ("maxUses", Number),
        ("expiresAt", WordsOrNull),
        ("offerIds", SeveralIfShown),
    ];
}

impl RuniqueForm for PromoCode {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

impl PromoCode {
    /// A code as members type it: upper case, a letter or digit first, then
    /// letters, digits, `_` or `-`, 2 to 32 in all.
    pub fn written(typed: &str) -> Option<String> {
        let code = typed.trim().to_uppercase();
        let is_plain = |byte: u8| byte.is_ascii_uppercase() || byte.is_ascii_digit();
        let mut bytes = code.bytes();
        let is_code = (2..=LONGEST_CODE).contains(&code.len())
            && bytes.next().is_some_and(is_plain)
            && bytes.all(|byte| is_plain(byte) || byte == b'_' || byte == b'-');
        is_code.then_some(code)
    }

    /// The code `sent` describes, over `existing` for a change. Refuses a
    /// code of the wrong form and one that takes nothing off. The error is a code the page
    /// translates.
    pub fn read(sent: &Value, existing: Option<&Model>) -> Result<ActiveModel, &'static str> {
        let code = match sent.get("code") {
            Some(sent) => sent.as_str().and_then(Self::written),
            None => existing.map(|existing| existing.code.clone()),
        };
        let Some(code) = code else {
            return Err("invalid_code");
        };

        // A percentage wins over an amount: a code is one or the other.
        let taken_off = |name: &str, kept: Option<i32>, most: f64| match sent.get(name) {
            Some(sent) => number(Some(sent))
                .filter(|number| *number > 0.0)
                .map(|number| number.floor().min(most) as i32)
                .filter(|number| *number > 0),
            None => kept
                .filter(|kept| *kept > 0)
                .map(|kept| kept.min(most as i32)),
        };
        let percent_off = taken_off(
            "percentOff",
            existing.and_then(|existing| existing.percent_off),
            MOST_PERCENT,
        );
        let amount_off = if percent_off.is_some() {
            None
        } else {
            taken_off(
                "amountOff",
                existing.and_then(|existing| existing.amount_off),
                HIGHEST_AMOUNT,
            )
        };
        if percent_off.is_none() && amount_off.is_none() {
            return Err("invalid_discount");
        }

        let max_uses = match sent.get("maxUses") {
            Some(Value::Null) => None,
            Some(Value::String(text)) if text.is_empty() => None,
            // Anything that isn't a number of at least 1 counts for a single use.
            Some(sent) => Some(
                number(Some(sent))
                    .map(f64::floor)
                    .filter(|uses| *uses >= 1.0)
                    .map_or(1, |uses| uses.min(f64::from(i32::MAX)) as i32),
            ),
            None => existing.and_then(|existing| existing.max_uses),
        };
        let expires_at = match sent.get("expiresAt") {
            Some(sent) if is_empty(sent) => None,
            Some(sent) => date(sent),
            None => existing.and_then(|existing| existing.expires_at),
        };
        let offer_ids = match sent.get("offerIds").and_then(Value::as_array) {
            Some(sent) => {
                let mut ids: Vec<String> = Vec::new();
                for id in sent.iter().filter_map(Value::as_str) {
                    if is_offer_id(id) && !ids.iter().any(|kept| kept == id) {
                        ids.push(id.to_string());
                    }
                }
                ids.truncate(MOST_OFFERS);
                ids
            }
            None => existing
                .and_then(|existing| existing.offer_ids.clone())
                .unwrap_or_default(),
        };
        let enabled = sent
            .get("enabled")
            .and_then(Value::as_bool)
            .or(existing.map(|existing| existing.enabled))
            .unwrap_or(true);

        Ok(ActiveModel {
            code: Set(code),
            percent_off: Set(percent_off),
            amount_off: Set(amount_off),
            max_uses: Set(max_uses),
            expires_at: Set(expires_at),
            offer_ids: Set(Some(offer_ids)),
            enabled: Set(enabled),
            ..Default::default()
        })
    }
}

/// The identifier of an offer, as the bot writes them.
fn is_offer_id(id: &str) -> bool {
    (20..=32).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

/// Whether JavaScript takes the value for false: nothing to read in it.
fn is_empty(sent: &Value) -> bool {
    match sent {
        Value::Null => true,
        Value::Bool(value) => !value,
        Value::Number(number) => number.as_f64() == Some(0.0),
        Value::String(text) => text.is_empty(),
        Value::Array(_) | Value::Object(_) => false,
    }
}

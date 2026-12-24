//! `POST /api/shop-admin/{guild_id}/codes` and
//! `PATCH /api/shop-admin/{guild_id}/codes/{code_id}`: a code that lowers a
//! price (`guild::economy::shop::promo_codes::create`,
//! `guild::economy::shop::promo_codes::change`). `offerIds` goes as a JSON list.
//! These routes refuse with codes the page translates.
use runique::prelude::{serde_json::json, *};

use crate::{
    entities::shop_promo_code,
    formulaires::shared::{leave_labels_to_page, refuse_saying, sent_in_camel_case},
};

const INVALID_CODE: &str = "invalid_code";
const MOST_OFFERS: usize = 100;
/// The highest price of an offer, hence the highest amount taken off.
const HIGHEST_AMOUNT: i32 = 100_000_000;

/// A code as members type it: a letter or digit first, 2 to 32 characters in
/// all.
static ONE_CODE: LazyLock<Regex> =
    LazyLock::new(|| Regex::new("^[A-Z0-9][A-Z0-9_-]{1,31}$").expect("the pattern is valid"));

#[form(
    schema = shop_promo_code,
    fields = [code, percent_off, amount_off, max_uses, expires_at, offer_ids, enabled]
)]
pub struct PromoCode;

impl PromoCode {
    pub const NAME: &'static str = "code";
}

/// The identifier of an offer, as the bot writes them.
fn is_offer_id(id: &str) -> bool {
    (20..=32).contains(&id.len()) && id.bytes().all(|byte| byte.is_ascii_alphanumeric())
}

#[async_trait]
impl RuniqueForm for PromoCode {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        if let Some(code) = form.field_mut("code") {
            code.set_required(true, Some(INVALID_CODE));
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        match name {
            "code" => {
                let code = self.cleaned::<String>(name).unwrap_or_default();
                let code = code.to_uppercase();
                if !ONE_CODE.is_match(&code) {
                    return refuse_saying(self.forms_mut(), name, INVALID_CODE.to_string());
                }
                self.add_value(name, &code);
            }
            "percent_off" | "amount_off" => {
                let most = if name == "percent_off" {
                    100
                } else {
                    HIGHEST_AMOUNT
                };
                let taken = self.cleaned::<i32>(name).filter(|taken| *taken >= 1);
                let taken = taken.map(|taken| taken.min(most).to_string());
                self.add_value(name, &taken.unwrap_or_default());
            }
            // Less than one use counts for a single one.
            "max_uses" if self.cleaned::<i32>(name).is_some_and(|uses| uses < 1) => {
                self.add_value(name, "1");
            }
            "offer_ids" => {
                let mut seen = HashSet::new();
                let mut offers = self.cleaned::<Vec<String>>(name).unwrap_or_default();
                offers.retain(|id| is_offer_id(id) && seen.insert(id.clone()));
                offers.truncate(MOST_OFFERS);
                self.add_value(name, &json!(offers).to_string());
            }
            _ => {}
        }
        true
    }

    /// A code takes off a percentage or an amount, never both nor nothing.
    async fn clean(&mut self) -> Result<(), StrMap> {
        if self.cleaned::<i32>("percent_off").is_some() {
            self.add_value("amount_off", "");
        } else if self.cleaned::<i32>("amount_off").is_none() {
            let why = "invalid_discount".to_string();
            return Err(StrMap::from([("percent_off".to_string(), why)]));
        }
        Ok(())
    }
}

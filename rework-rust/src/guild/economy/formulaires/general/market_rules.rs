//! What the members may sell and on what terms: `/marketplace/rules`, and
//! `PATCH /api/dashboard/guilds/{guild_id}/marketplace/settings`
//! (`guild::economy::marketplace::settings::change`). One wrong value refuses them all.
use runique::prelude::{serde_json::Value, *};

use base_database::db::set_if_present;
use base_writing::format::is_discord_id;
use entities_games::economy_config::{self, ActiveModel};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Number, Several, Toggle, WordsOrNull},
    describe,
};

/// The least and the most (`packages/shared/src/economy/marketplace.ts`).
pub type Limits = (i32, i32);
/// Of the price of a sale, in percent.
pub const TAX: Limits = (0, 50);
pub const HOURS: Limits = (1, 168);
pub const LISTINGS: Limits = (0, 100);
/// Of one item: a limit on the whole lot would be passed by selling ten at once.
pub const PRICE: Limits = (1, 100_000_000);
pub const BID_STEP: Limits = (0, 50);
/// The minutes left after a bid at the last moment.
pub const EXTENSION: Limits = (0, 60);
pub const BIG_SALE: Limits = (0, 100_000_000);
pub const MOST_BLOCKED: usize = 200;
const LONGEST_ITEM_ID: usize = 64;

#[form(
    schema = economy_config,
    fields = [
        marketplace_tax_percent, market_max_duration_hours, market_max_listings,
        market_min_unit_price, market_max_unit_price, market_bid_step_percent,
        market_anti_snipe_min, market_big_sale_price, market_lock_bid_auctions,
        market_dm_enabled, market_announce_listings, market_blocked_item_ids,
        market_announce_channel_id
    ]
)]
pub struct MarketRules;

impl PageForm for MarketRules {
    const NAME: &'static str = "market_rules";
    const FIELDS: &'static [Field] = &[
        ("marketplaceTaxPercent", Number),
        ("marketMaxDurationHours", Number),
        ("marketMaxListings", Number),
        ("marketMinUnitPrice", Number),
        ("marketMaxUnitPrice", Number),
        ("marketBidStepPercent", Number),
        ("marketAntiSnipeMin", Number),
        ("marketBigSalePrice", Number),
        ("marketLockBidAuctions", Toggle),
        ("marketDmEnabled", Toggle),
        ("marketAnnounceListings", Toggle),
        ("marketBlockedItemIds", Several),
        ("marketAnnounceChannelId", WordsOrNull),
    ];
}

impl RuniqueForm for MarketRules {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

/// The rules sent.
pub struct SentRules {
    pub row: ActiveModel,
    /// What the journal calls those that change.
    pub names: Vec<&'static str>,
}

/// The rules as they are read, one after the other.
struct Reader<'a> {
    sent: &'a Value,
    names: Vec<&'static str>,
}

impl<'a> Reader<'a> {
    /// `None` for a wrong value, nothing in it for one that isn't sent.
    fn read<T>(
        &mut self,
        field: &str,
        name: &'static str,
        reading: impl FnOnce(&'a Value) -> Option<T>,
    ) -> Option<Option<T>> {
        let Some(value) = self.sent.get(field) else {
            return Some(None);
        };
        self.names.push(name);
        reading(value).map(Some)
    }

    fn number(
        &mut self,
        field: &str,
        name: &'static str,
        (least, most): Limits,
    ) -> Option<Option<i32>> {
        self.read(field, name, |value| {
            let number = value.as_f64().filter(|number| number.fract() == 0.0)?;
            let is_allowed = (f64::from(least)..=f64::from(most)).contains(&number);
            is_allowed.then_some(number as i32)
        })
    }

    fn switch(&mut self, field: &str, name: &'static str) -> Option<Option<bool>> {
        self.read(field, name, Value::as_bool)
    }
}

/// Each item once.
fn items(value: &Value) -> Option<Vec<String>> {
    let sent = value.as_array().filter(|sent| sent.len() <= MOST_BLOCKED)?;
    let mut item_ids: Vec<String> = Vec::with_capacity(sent.len());
    for item_id in sent {
        let item_id = item_id.as_str().filter(|item_id| {
            !item_id.is_empty() && item_id.encode_utf16().count() <= LONGEST_ITEM_ID
        })?;
        if !item_ids.iter().any(|known| known == item_id) {
            item_ids.push(item_id.to_string());
        }
    }
    Some(item_ids)
}

fn channel(value: &Value) -> Option<Option<String>> {
    match value {
        Value::Null => Some(None),
        Value::String(id) if is_discord_id(id) => Some(Some(id.clone())),
        _ => None,
    }
}

impl MarketRules {
    /// `None` when a value is wrong, or when nothing is to change.
    pub fn read(sent: &Value) -> Option<SentRules> {
        let names = Vec::new();
        let mut sent = Reader { sent, names };
        let tax = sent.number("marketplaceTaxPercent", "taxe", TAX)?;
        let hours = sent.number("marketMaxDurationHours", "durée maximale", HOURS)?;
        let listings = sent.number("marketMaxListings", "annonces par membre", LISTINGS)?;
        let least = sent.number("marketMinUnitPrice", "prix minimum", PRICE)?;
        let most = sent.number("marketMaxUnitPrice", "prix maximum", PRICE)?;
        let step = sent.number("marketBidStepPercent", "pas d'enchère", BID_STEP)?;
        let extension = sent.number("marketAntiSnipeMin", "prolongation de fin", EXTENSION)?;
        let big_sale = "annonce des grosses ventes";
        let big_sale = sent.number("marketBigSalePrice", big_sale, BIG_SALE)?;
        let lock = sent.switch("marketLockBidAuctions", "blocage du retrait")?;
        let in_private = sent.switch("marketDmEnabled", "messages privés")?;
        let listed = "annonce des mises en vente";
        let listed = sent.switch("marketAnnounceListings", listed)?;
        let blocked = sent.read("marketBlockedItemIds", "objets interdits", items)?;
        let channel = sent.read("marketAnnounceChannelId", "salon des annonces", channel)?;
        let row = ActiveModel {
            marketplace_tax_percent: set_if_present(tax),
            market_max_duration_hours: set_if_present(hours),
            market_max_listings: set_if_present(listings),
            market_min_unit_price: set_if_present(least),
            market_max_unit_price: set_if_present(most),
            market_bid_step_percent: set_if_present(step),
            market_anti_snipe_min: set_if_present(extension),
            market_big_sale_price: set_if_present(big_sale),
            market_lock_bid_auctions: set_if_present(lock),
            market_dm_enabled: set_if_present(in_private),
            market_announce_listings: set_if_present(listed),
            market_blocked_item_ids: set_if_present(blocked.map(Some)),
            market_announce_channel_id: set_if_present(channel),
            ..Default::default()
        };
        let names = sent.names;
        (!names.is_empty()).then_some(SentRules { row, names })
    }
}

//! What the shop sells: `/economy/boutique/offers/save/{offer_id}`,
//! `POST /api/shop-admin/{guild_id}/offers` and its `PATCH` of an offer
//! (`guild::economy::shop::offer_changes`). These routes refuse with codes the page
//! translates.
use std::ops::RangeInclusive;

use runique::prelude::{serde_json::Value, *};

use base::common::{
    web::sent_values::{cut_text, number, text},
    writing::format::is_discord_id,
};
use entities_games::shop_offer::{self, ActiveModel, ShopOfferKind};
use form_shared::page_form::{
    Field, PageForm,
    Sent::{Number, Several, ToggleIfShown, Words},
    describe,
};

const LONGEST_NAME: usize = 80;
const LONGEST_DESCRIPTION: usize = 600;
const LONGEST_CATEGORY: usize = 40;
const LONGEST_ADDRESS: usize = 500;
const LONGEST_ITEM_ID: usize = 36;
const MOST_ROLES: usize = 10;

const PRICE: RangeInclusive<i32> = 0..=100_000_000;
const DAYS: RangeInclusive<i32> = 1..=365;
const COPIES: RangeInclusive<i32> = 1..=1_000;
const POINTS: RangeInclusive<i32> = 1..=1_000_000;
const STOCK: RangeInclusive<i32> = 0..=1_000_000;
const PER_MEMBER: RangeInclusive<i32> = 1..=1_000;
const LEVEL: RangeInclusive<i32> = 0..=1_000;

/// A whole number brought back within `limits`; `None` for what isn't a
/// number, an empty text for one.
fn whole_number_within(sent: Option<&Value>, limits: RangeInclusive<i32>) -> Option<i32> {
    let is_number = match sent? {
        Value::Number(_) => true,
        Value::String(text) => !text.trim().is_empty(),
        _ => false,
    };
    let number = number(sent).filter(|_| is_number)?;
    let (least, most) = (f64::from(*limits.start()), f64::from(*limits.end()));
    Some(number.floor().clamp(least, most) as i32)
}

/// Nothing sent, or an empty field of the form.
fn is_blank(sent: Option<&Value>) -> bool {
    sent.is_none_or(|sent| sent.is_null() || sent.as_str() == Some(""))
}

/// The picture of an offer: a secure address without any space.
fn picture(sent: Option<&Value>) -> Option<&str> {
    let address = text(sent);
    let rest = address
        .get(..8)
        .filter(|scheme| scheme.eq_ignore_ascii_case("https://"))
        .map(|_| &address[8..])?;
    let is_one = !rest.is_empty() && !rest.contains(char::is_whitespace);
    is_one.then(|| cut_text(address, LONGEST_ADDRESS))
}

/// An offer is turned on and off from its line: `enabled` has no field here.
#[form(
    schema = shop_offer,
    fields = [
        kind, name, description, image_url, category, price, role_id, duration_days, item_id,
        quantity, stock, per_member_limit, min_level, requires_approval, giftable
    ]
)]
pub struct ShopOffer;

/// What its kind doesn't show isn't sent.
impl PageForm for ShopOffer {
    const NAME: &'static str = "offer_details";
    const FIELDS: &'static [Field] = &[
        ("kind", Words),
        ("name", Words),
        ("price", Number),
        ("description", Words),
        ("roleId", Words),
        ("durationDays", Number),
        ("itemId", Words),
        ("quantity", Number),
        ("category", Words),
        ("imageUrl", Words),
        ("stock", Number),
        ("perMemberLimit", Number),
        ("minLevel", Number),
        ("requiredRoleIds", Several),
        ("requiresApproval", ToggleIfShown),
        ("giftable", ToggleIfShown),
    ];
}

impl RuniqueForm for ShopOffer {
    fn customize(form: &mut Forms) {
        describe::<Self>(form);
    }
}

impl ShopOffer {
    /// The offer `sent` describes. It keeps only what its kind goes by: changing
    /// the kind leaves no role on an offer of experience. The error is a code the page
    /// translates.
    pub fn read(sent: &Value) -> Result<ActiveModel, &'static str> {
        let field = |name: &str| sent.get(name);

        let kind = match field("kind").and_then(Value::as_str) {
            Some("ROLE") => ShopOfferKind::Role,
            Some("ITEM") => ShopOfferKind::Item,
            Some("XP") => ShopOfferKind::Xp,
            Some("SUBSCRIPTION") => ShopOfferKind::Subscription,
            Some("CUSTOM") => ShopOfferKind::Custom,
            _ => return Err("invalid_kind"),
        };
        let is_role = kind == ShopOfferKind::Role;
        let is_item = kind == ShopOfferKind::Item;
        let is_subscription = kind == ShopOfferKind::Subscription;
        let is_custom = kind == ShopOfferKind::Custom;

        let name = cut_text(text(field("name")), LONGEST_NAME);
        if name.is_empty() {
            return Err("name_required");
        }
        let Some(price) = whole_number_within(field("price"), PRICE) else {
            return Err("invalid_price");
        };
        let role_id = field("roleId").and_then(Value::as_str);
        let role_id = role_id.filter(|id| (is_role || is_subscription) && is_discord_id(id));
        if (is_role || is_subscription) && role_id.is_none() {
            return Err("role_required");
        }
        let item_id = field("itemId").and_then(Value::as_str);
        let item_id = item_id.filter(|id| is_item && (1..=LONGEST_ITEM_ID).contains(&id.len()));
        if is_item && item_id.is_none() {
            return Err("item_required");
        }
        // A role may be given for good; a subscription always has a period.
        let has_days = is_subscription || (is_role && !is_blank(field("durationDays")));
        let days = whole_number_within(field("durationDays"), DAYS).filter(|_| has_days);
        if has_days && days.is_none() {
            return Err("invalid_duration");
        }
        let quantity = match kind {
            ShopOfferKind::Item => whole_number_within(field("quantity"), COPIES),
            ShopOfferKind::Xp => whole_number_within(field("quantity"), POINTS),
            _ => Some(1),
        };
        let Some(quantity) = quantity else {
            return Err("invalid_quantity");
        };

        let mut roles: Vec<String> = Vec::new();
        let asked = field("requiredRoleIds").and_then(Value::as_array);
        for id in asked.into_iter().flatten().filter_map(Value::as_str) {
            if is_discord_id(id) && roles.len() < MOST_ROLES && roles.iter().all(|kept| kept != id)
            {
                roles.push(id.to_string());
            }
        }
        let is_off = |name: &str| field(name) == Some(&Value::Bool(false));
        let category = cut_text(text(field("category")), LONGEST_CATEGORY);
        let description = cut_text(text(field("description")), LONGEST_DESCRIPTION);
        Ok(ActiveModel {
            kind: Set(kind),
            name: Set(name.to_string()),
            description: Set(description.to_string()),
            image_url: Set(picture(field("imageUrl")).map(str::to_string)),
            category: Set((!category.is_empty()).then(|| category.to_string())),
            price: Set(price),
            role_id: Set(role_id.map(str::to_string)),
            duration_days: Set(days),
            item_id: Set(item_id.map(str::to_string)),
            quantity: Set(quantity),
            stock: Set(whole_number_within(field("stock"), STOCK)),
            per_member_limit: Set(whole_number_within(field("perMemberLimit"), PER_MEMBER)),
            required_role_ids: Set(Some(roles)),
            min_level: Set(whole_number_within(field("minLevel"), LEVEL).unwrap_or(0)),
            // Done by hand: the staff always validates it.
            requires_approval: Set(
                is_custom || field("requiresApproval") == Some(&Value::Bool(true))
            ),
            // A subscription is paid by whoever enjoys it.
            giftable: Set(!is_subscription && !is_off("giftable")),
            enabled: Set(!is_off("enabled")),
            ..Default::default()
        })
    }
}

//! `POST /api/shop-admin/{guild_id}/offers` and
//! `PATCH /api/shop-admin/{guild_id}/offers/{offer_id}`: something the shop
//! sells (`guild::economy::shop::offer_changes::create`,
//! `guild::economy::shop::offer_changes::change`). `requiredRoleIds` goes as a
//! JSON list. These routes refuse with codes the page translates.
use runique::prelude::{serde_json::json, *};

use crate::{
    common::{format::is_discord_id, sent_values::cut},
    entities::shop_offer::{self, ShopOfferKind as Kind},
    formulaires::shared::{leave_labels_to_page, sent_in_camel_case},
};

const LONGEST_NAME: usize = 80;
const LONGEST_DESCRIPTION: usize = 600;
const LONGEST_CATEGORY: usize = 40;
const LONGEST_ADDRESS: usize = 500;
const LONGEST_ITEM_ID: usize = 36;
const MOST_ROLES: usize = 10;

#[form(
    schema = shop_offer,
    fields = [
        kind, name, description, image_url, category, price, role_id, duration_days, item_id,
        quantity, stock, per_member_limit, required_role_ids, min_level, requires_approval,
        giftable, enabled
    ]
)]
pub struct ShopOffer;

impl ShopOffer {
    pub const NAME: &'static str = "offer";
}

/// The picture of an offer: a secure address without any space.
fn picture(sent: &str) -> Option<&str> {
    const SECURE: &str = "https://";
    let address = sent.trim();
    let scheme = address.get(..SECURE.len())?;
    let rest = address.get(SECURE.len()..)?;
    let is_one = scheme.eq_ignore_ascii_case(SECURE)
        && !rest.is_empty()
        && !rest.contains(char::is_whitespace);
    is_one.then(|| cut(address, LONGEST_ADDRESS))
}

#[async_trait]
impl RuniqueForm for ShopOffer {
    fn customize(form: &mut Forms) {
        leave_labels_to_page(form);
        sent_in_camel_case::<Self>(form);
        for (name, code) in [
            ("kind", "invalid_kind"),
            ("name", "name_required"),
            ("price", "invalid_price"),
        ] {
            if let Some(field) = form.field_mut(name) {
                field.set_required(true, Some(code));
            }
        }
        for name in ["description", "quantity", "min_level"] {
            form.field_required(name, false);
        }
    }

    async fn clean_field(&mut self, name: &str) -> bool {
        let (least, most) = match name {
            "price" => (0, 100_000_000),
            "stock" => (0, 1_000_000),
            "per_member_limit" => (1, 1_000),
            "min_level" => (0, 1_000),
            "name" | "description" | "category" | "image_url" => {
                let sent = self.cleaned::<String>(name).unwrap_or_default();
                let kept = match name {
                    "name" => cut(&sent, LONGEST_NAME),
                    "description" => cut(&sent, LONGEST_DESCRIPTION),
                    "category" => cut(&sent, LONGEST_CATEGORY),
                    _ => picture(&sent).unwrap_or_default(),
                };
                self.add_value(name, kept);
                return true;
            }
            "required_role_ids" => {
                let mut seen = HashSet::new();
                let mut roles = self.cleaned::<Vec<String>>(name).unwrap_or_default();
                roles.retain(|id| is_discord_id(id) && seen.insert(id.clone()));
                roles.truncate(MOST_ROLES);
                self.add_value(name, &json!(roles).to_string());
                return true;
            }
            _ => return true,
        };
        if let Some(number) = self.cleaned::<i32>(name) {
            self.add_value(name, &number.clamp(least, most).to_string());
        } else if name == "min_level" {
            self.add_value(name, "0");
        }
        true
    }

    /// Refuses the first thing the kind of the offer asks for and doesn't have.
    /// What only the other kinds use is emptied: changing the kind leaves no
    /// role on an offer of experience.
    async fn clean(&mut self) -> Result<(), StrMap> {
        let refused = |field: &str, code: &str| {
            let refusal = (field.to_string(), code.to_string());
            Err(StrMap::from([refusal]))
        };
        let kind = self.cleaned_enum::<Kind>("kind");
        let is_subscription = matches!(kind, Some(Kind::Subscription));
        let has_role = is_subscription || matches!(kind, Some(Kind::Role));
        let is_item = matches!(kind, Some(Kind::Item));

        let role_id = self.cleaned::<String>("role_id").unwrap_or_default();
        if !has_role {
            self.add_value("role_id", "");
        } else if !is_discord_id(&role_id) {
            return refused("role_id", "role_required");
        }
        let item_id = self.cleaned::<String>("item_id").unwrap_or_default();
        if !is_item {
            self.add_value("item_id", "");
        } else if !(1..=LONGEST_ITEM_ID).contains(&item_id.len()) {
            return refused("item_id", "item_required");
        }

        // A role may be given for good; a subscription always has a period.
        let days = self.cleaned::<i32>("duration_days").filter(|_| has_role);
        if is_subscription && days.is_none() {
            return refused("duration_days", "invalid_duration");
        }
        let days = days.map(|days| days.clamp(1, 365).to_string());
        self.add_value("duration_days", &days.unwrap_or_default());

        let quantity = match kind {
            Some(Kind::Item) => self.cleaned::<i32>("quantity").map(|n| n.clamp(1, 1_000)),
            Some(Kind::Xp) => self
                .cleaned::<i32>("quantity")
                .map(|n| n.clamp(1, 1_000_000)),
            _ => Some(1),
        };
        let Some(quantity) = quantity else {
            return refused("quantity", "invalid_quantity");
        };
        self.add_value("quantity", &quantity.to_string());

        // Done by hand: the staff always validates it.
        if matches!(kind, Some(Kind::Custom)) {
            self.add_value("requires_approval", "true");
        }
        // A subscription is paid by whoever enjoys it.
        if is_subscription {
            self.add_value("giftable", "false");
        }
        Ok(())
    }
}

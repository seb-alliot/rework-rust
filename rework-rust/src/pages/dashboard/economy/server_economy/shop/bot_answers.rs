//! What the bot answers about the shop.
use runique::prelude::*;

use pages_core::dashboard::shared::{
    forms::form_choices::Choice, writing::translated_texts::without_custom_emoji,
};

/// `/api/shop-admin/{guild_id}`, as the bot answers it.
#[derive(Deserialize)]
pub(super) struct Answer {
    pub(super) settings: Settings,
    pub(super) currency: Currency,
    pub(super) channels: Vec<Choice>,
    pub(super) offers: Vec<Offer>,
    pub(super) codes: Vec<Code>,
    pub(super) pending: Vec<Order>,
    pub(super) recent: Vec<Order>,
    pub(super) items: Vec<Item>,
    pub(super) roles: Vec<Role>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Settings {
    pub(super) enabled: bool,
    pub(super) approval_channel_id: Option<String>,
    pub(super) log_channel_id: Option<String>,
    pub(super) grace_days: i64,
    #[serde(default)]
    pub(super) web_shop_enabled: bool,
    pub(super) web_shop_title: Option<String>,
    pub(super) web_shop_description: Option<String>,
    pub(super) web_shop_accent_color: Option<String>,
    pub(super) web_shop_banner_url: Option<String>,
    pub(super) web_shop_custom_css: Option<String>,
}

#[derive(Deserialize)]
pub(super) struct Currency {
    pub(super) name: String,
    pub(super) emoji: String,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum Kind {
    Role,
    Item,
    Xp,
    Subscription,
    Custom,
}

impl Kind {
    pub(super) const ALL: [Self; 5] = [
        Self::Role,
        Self::Item,
        Self::Xp,
        Self::Subscription,
        Self::Custom,
    ];

    /// What the bot calls it, its name and what it is.
    pub(super) fn texts(self) -> (&'static str, &'static str, &'static str) {
        match self {
            Self::Role => ("ROLE", "ste_shop_kind_role", "ste_shop_kind_role_hint"),
            Self::Item => ("ITEM", "ste_shop_kind_item", "ste_shop_kind_item_hint"),
            Self::Xp => ("XP", "ste_shop_kind_xp", "ste_shop_kind_xp_hint"),
            Self::Subscription => (
                "SUBSCRIPTION",
                "ste_shop_kind_subscription",
                "ste_shop_kind_subscription_hint",
            ),
            Self::Custom => (
                "CUSTOM",
                "ste_shop_kind_custom",
                "ste_shop_kind_custom_hint",
            ),
        }
    }
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Offer {
    pub(super) id: String,
    pub(super) kind: Kind,
    pub(super) name: String,
    #[serde(default)]
    pub(super) description: String,
    pub(super) image_url: Option<String>,
    pub(super) category: Option<String>,
    pub(super) price: i64,
    pub(super) role_id: Option<String>,
    pub(super) duration_days: Option<i64>,
    pub(super) item_id: Option<String>,
    pub(super) quantity: i64,
    pub(super) stock: Option<i64>,
    pub(super) per_member_limit: Option<i64>,
    #[serde(default)]
    pub(super) required_role_ids: Vec<String>,
    pub(super) min_level: i64,
    pub(super) requires_approval: bool,
    pub(super) giftable: bool,
    pub(super) enabled: bool,
    #[serde(rename = "sales30d")]
    pub(super) sales: Sales,
}

#[derive(Deserialize)]
pub(super) struct Sales {
    pub(super) count: i64,
    pub(super) revenue: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Code {
    pub(super) id: String,
    pub(super) code: String,
    pub(super) percent_off: Option<i64>,
    pub(super) amount_off: Option<i64>,
    pub(super) max_uses: Option<i64>,
    pub(super) uses: i64,
    #[serde(default)]
    pub(super) offer_ids: Vec<String>,
    pub(super) expires_at: Option<DateTime<Utc>>,
    pub(super) enabled: bool,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub(super) struct Order {
    pub(super) id: String,
    pub(super) offer_name: String,
    pub(super) buyer_id: String,
    pub(super) recipient_id: String,
    pub(super) buyer_name: String,
    pub(super) recipient_name: String,
    pub(super) price: i64,
    pub(super) list_price: i64,
    pub(super) status: Status,
    pub(super) source: String,
    pub(super) note: Option<String>,
    pub(super) created_at: DateTime<Utc>,
}

#[derive(Clone, Copy, Deserialize)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub(super) enum Status {
    Pending,
    Completed,
    Refused,
}

#[derive(Deserialize)]
pub(super) struct Item {
    pub(super) id: String,
    pub(super) name: String,
    #[serde(default)]
    emoji: String,
}

#[derive(Deserialize)]
pub(super) struct Role {
    pub(super) id: String,
    pub(super) name: String,
    pub(super) color: String,
    /// The bot may give it.
    pub(super) assignable: bool,
}

impl Item {
    pub(super) fn label(&self) -> String {
        let emoji = without_custom_emoji(&self.emoji);
        format!("{emoji} {}", self.name).trim().to_owned()
    }
}

//! The lotteries of the server, as our routes answer them.
use runique::chrono::TimeDelta;
use runique::prelude::*;

use dashboard_frame::people::assignable_roles::BotRights;

/// Our routes refuse to open a lottery drawn sooner or later than this.
pub const SHORTEST: TimeDelta = TimeDelta::minutes(5);
pub const LONGEST: TimeDelta = TimeDelta::days(90);

/// What `/lotteries` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Answer {
    pub lotteries: Vec<Lottery>,
    #[serde(default)]
    pub items: Vec<Item>,
    pub economy_enabled: bool,
    pub rpg_enabled: bool,
    pub currency: Currency,
    pub bot_role_access: Option<BotRights>,
    pub can_create_events: Option<bool>,
}

#[derive(Deserialize)]
pub struct Item {
    pub id: String,
    pub name: String,
    pub emoji: Option<String>,
}

#[derive(Deserialize)]
pub struct Currency {
    pub name: String,
    pub emoji: String,
}

#[derive(Clone, Copy, Deserialize, PartialEq)]
#[serde(rename_all = "SCREAMING_SNAKE_CASE")]
pub enum Status {
    Draft,
    Open,
    Drawn,
    Cancelled,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Lottery {
    pub id: String,
    pub title: String,
    #[serde(default)]
    pub description: String,
    pub status: Status,
    pub channel_id: Option<String>,
    pub ends_at: DateTime<Utc>,
    pub opened_at: Option<DateTime<Utc>>,
    pub drawn_at: Option<DateTime<Utc>>,
    pub cancelled_at: Option<DateTime<Utc>>,
    pub created_at: DateTime<Utc>,
    /// None when it is zero.
    pub max_tickets_per_member: i64,
    pub max_tickets: Option<i64>,
    pub request_channel_id: Option<String>,
    pub wheel_animation: bool,
    #[serde(default)]
    pub required_role_ids: Vec<String>,
    pub offers: Vec<Offer>,
    pub prizes: Vec<Prize>,
    pub appearance: Option<Appearance>,
    pub ticket_count: i64,
    pub participants: i64,
    /// Members interested in its Discord event.
    pub interested: Option<i64>,
    #[serde(default)]
    pub unrefunded_purchases: i64,
    pub message_url: Option<String>,
    #[serde(default)]
    pub winners: Vec<Winner>,
    #[serde(default)]
    pub requests: Vec<Request>,
}

/// A button that gives tickets.
#[derive(Clone, Deserialize)]
pub struct Offer {
    #[serde(flatten)]
    pub price: Price,
    pub tickets: i64,
    pub button: Option<ButtonLook>,
}

#[derive(Clone, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum Price {
    Coins {
        coins: i64,
    },
    Item {
        item_id: String,
        quantity: i64,
    },
    Free,
    /// Paid outside Discord, then accepted by the staff.
    Custom {
        label: String,
    },
}

#[derive(Clone, Deserialize)]
#[serde(
    tag = "kind",
    rename_all = "SCREAMING_SNAKE_CASE",
    rename_all_fields = "camelCase"
)]
pub enum Prize {
    Coins {
        coins: i64,
    },
    Item {
        item_id: String,
        quantity: i64,
    },
    Role {
        role_id: String,
    },
    /// Given by the staff.
    Custom {
        label: String,
    },
}

/// What is empty keeps the bot's own look.
#[derive(Clone, Default, Deserialize, Serialize)]
#[serde(default)]
pub struct ButtonLook {
    pub label: String,
    pub emoji: String,
    pub style: String,
}

#[derive(Clone, Default, Deserialize)]
#[serde(rename_all = "camelCase", default)]
pub struct Appearance {
    pub embed_color: String,
    pub image_url: String,
    pub mine_button: ButtonLook,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Winner {
    pub id: String,
    pub rank: i64,
    pub user_id: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    /// `None` when the bot can't read it any more.
    pub prize: Option<Prize>,
    pub paid_at: Option<DateTime<Utc>>,
    pub failure: Option<String>,
}

/// Tickets paid outside Discord, to accept once the staff got the payment.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Request {
    pub id: String,
    pub user_id: String,
    pub name: Option<String>,
    pub avatar_url: Option<String>,
    pub offer: Option<Offer>,
    pub created_at: DateTime<Utc>,
}

impl Offer {
    /// The item it is paid with, if any.
    pub fn item(&self) -> Option<&str> {
        match &self.price {
            Price::Item { item_id, .. } => Some(item_id),
            _ => None,
        }
    }
}

impl Prize {
    pub fn item(&self) -> Option<&str> {
        match self {
            Self::Item { item_id, .. } => Some(item_id),
            _ => None,
        }
    }

    pub fn role(&self) -> Option<&str> {
        match self {
            Self::Role { role_id } => Some(role_id),
            _ => None,
        }
    }
}

impl Lottery {
    pub fn is_over(&self) -> bool {
        matches!(self.status, Status::Drawn | Status::Cancelled)
    }

    pub fn prizes_to_give(&self) -> usize {
        self.winners
            .iter()
            .filter(|winner| winner.paid_at.is_none())
            .count()
    }

    /// The prizes the bot couldn't give; the others wait for the staff.
    pub fn failed_prizes(&self) -> usize {
        self.winners
            .iter()
            .filter(|winner| winner.paid_at.is_none() && !winner.is_given_by_staff())
            .count()
    }

    pub fn needs_attention(&self) -> bool {
        self.prizes_to_give() > 0 || self.unrefunded_purchases > 0
    }

    /// Items are held by the RPG, itself in the economy.
    pub fn uses_items(&self) -> bool {
        self.offers
            .iter()
            .any(|offer| matches!(offer.price, Price::Item { .. }))
            || self
                .prizes
                .iter()
                .any(|prize| matches!(prize, Prize::Item { .. }))
    }

    pub fn uses_economy(&self) -> bool {
        self.uses_items()
            || self
                .offers
                .iter()
                .any(|offer| matches!(offer.price, Price::Coins { .. }))
            || self
                .prizes
                .iter()
                .any(|prize| matches!(prize, Prize::Coins { .. }))
    }

    /// The text of what a draft lacks to be published.
    pub fn publish_blocker(&self, now: DateTime<Utc>) -> Option<&'static str> {
        if self.channel_id.is_none() {
            Some("lot_blocker_no_channel")
        } else if self.offers.is_empty() {
            Some("lot_blocker_no_offer")
        } else if self.prizes.is_empty() {
            Some("lot_blocker_no_prize")
        } else if self.ends_at - now < SHORTEST {
            Some("lot_error_end_too_soon")
        } else {
            None
        }
    }

    /// Out of 100, when the lottery has a most.
    pub fn sold_percent(&self) -> Option<i64> {
        let most = self.max_tickets.filter(|most| *most > 0)?;
        let sold = self.ticket_count as f64 / most as f64 * 100.0;
        Some(sold.round().min(100.0) as i64)
    }
}

impl Winner {
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.user_id)
    }

    pub fn is_given_by_staff(&self) -> bool {
        matches!(self.prize, Some(Prize::Custom { .. }))
    }
}

impl Request {
    pub fn name(&self) -> &str {
        self.name.as_deref().unwrap_or(&self.user_id)
    }
}

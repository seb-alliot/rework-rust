//! What `guild_billing` answers of the plan of the server, and of all the member pays.
use runique::{
    chrono::{DateTime, Utc},
    prelude::*,
};

/// The plan of the server, and the plans on sale.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Status {
    /// False when the instance has no Stripe key.
    pub enabled: bool,
    pub plan: String,
    pub plan_name: String,
    /// As Stripe names it: `active`, `past_due`, `canceled`…
    pub status: Option<String>,
    pub current_period_end: Option<DateTime<Utc>>,
    pub cancel_at_period_end: bool,
    /// A Stripe subscription is attached, even a closed one.
    pub has_subscription: bool,
    /// It still lives at Stripe, even unpaid: it is managed at the portal.
    pub has_live_subscription: bool,
    pub trial: Option<Trial>,
    /// False for a staff member who only reads.
    pub can_manage: Option<bool>,
    pub referral: Option<Referral>,
    pub plans: Vec<PlanCard>,
    pub member_count: Option<i64>,
    /// The plan made for the size of the server.
    pub eligible_plan: Option<String>,
}

/// The free trial a referral code gives: possible or not, and why.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Trial {
    pub available: bool,
    pub days: i64,
    pub reason: Option<String>,
}

/// The member's own code, and how many servers used it.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Referral {
    pub code: String,
    pub discount_percent: f64,
    pub referred: i64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct PlanCard {
    pub key: String,
    pub name: String,
    pub tagline: String,
    pub description: String,
    /// The sizes the plan serves, none for the free one.
    pub member_range: Option<MemberRange>,
    pub price_cents: Option<Price>,
    /// False when it isn't sold online, or when a Stripe price is missing.
    pub purchasable: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct MemberRange {
    pub min: i64,
    pub max: Option<i64>,
}

#[derive(Deserialize, Default, Clone, Copy)]
#[serde(default)]
pub struct Price {
    pub month: f64,
    pub year: f64,
}

/// Every server the member pays for, whichever is open.
#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Overview {
    pub guilds: Vec<Paid>,
    pub total_monthly_cents: f64,
}

#[derive(Deserialize, Default)]
#[serde(rename_all = "camelCase", default)]
pub struct Paid {
    pub guild_id: String,
    pub name: String,
    pub icon_url: Option<String>,
    pub plan_name: String,
    pub status: Option<String>,
    pub interval: Option<String>,
    /// 0 without a running Stripe subscription.
    pub amount_cents: f64,
    pub current_period_end: Option<DateTime<Utc>>,
    pub cancel_at_period_end: bool,
    pub access_expires_at: Option<DateTime<Utc>>,
    pub network: Option<Network>,
    /// A Stripe customer exists: invoices and cancelling go through the portal.
    pub has_portal: bool,
}

#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Network {
    pub name: String,
}

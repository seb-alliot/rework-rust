//! The plan offered at the end of the setup: the one the bot sells, at its prices, with
//! the trial it grants.
use runique::prelude::*;

use crate::track_list::{TRACKS, Track};
use page_billing::{PlanCard, Price, Status, price, yearly_saving};
use tools::writing::translated_texts::{decimal, number, text, text_with};

const FREE: &str = "FREE";
const MONTHS_PER_YEAR: f64 = 12.0;

/// The tracks whose modules the plan opens.
const PAID_TRACKS: [&str; 5] = ["economy", "animation", "staff", "mcp", "logs"];

#[derive(Serialize)]
pub struct Offer {
    plan: String,
    name: String,
    description: String,
    month: Option<String>,
    /// Without one, the plan is only paid by the month.
    year: Option<YearlyPrice>,
    /// `None` for who can't have it: the bot decides again when it is paid.
    trial: Option<Trial>,
    paid_tracks: Vec<PaidTrack>,
    /// What the main button says.
    starts: String,
}

#[derive(Serialize)]
struct YearlyPrice {
    price: String,
    per_month: String,
    /// What a year paid by the month would cost more.
    saved: Option<String>,
    /// The same as `−17%`.
    saving: Option<String>,
    monthly_label: String,
    yearly_label: String,
}

#[derive(Serialize)]
struct Trial {
    banner: String,
    /// `{code}` is written by the script.
    referral: String,
    includes: String,
}

#[derive(Serialize)]
struct PaidTrack {
    key: &'static str,
    label: String,
    icon: &'static str,
}

pub fn track_label(track: &Track) -> String {
    text(&format!("onb_track_{}", track.key))
}

impl Offer {
    /// The first plan sold online, if any.
    pub fn of(billing: &Status) -> Option<Self> {
        let sold = |plan: &&PlanCard| plan.purchasable && plan.key != FREE;
        let plan = billing.plans.iter().find(sold)?;
        let trial = billing.trial.as_ref();
        let days = trial.filter(|trial| trial.available && trial.days > 0);
        let days = days.map(|trial| number(trial.days));
        let discount = billing.referral.as_ref();
        let discount = discount.map_or(0.0, |referral| referral.discount_percent);
        let paid_tracks = TRACKS
            .iter()
            .filter(|track| PAID_TRACKS.contains(&track.key));
        Some(Self {
            plan: plan.key.clone(),
            name: plan.name.clone(),
            description: plan.description.clone(),
            month: plan.price_cents.map(|cents| price(cents.month)),
            year: plan
                .price_cents
                .filter(|cents| cents.year > 0.0)
                .map(|cents| YearlyPrice::of(plan, cents)),
            starts: days.as_ref().map_or_else(
                || text("obx_co_start"),
                |days| text_with("obx_co_trial", &[("days", days)]),
            ),
            trial: days.map(|days| Trial::of(&days, discount)),
            paid_tracks: paid_tracks
                .map(|track| PaidTrack {
                    key: track.key,
                    label: track_label(track),
                    icon: track.icon,
                })
                .collect(),
        })
    }
}

impl YearlyPrice {
    fn of(plan: &PlanCard, cents: Price) -> Self {
        let saved = cents.month * MONTHS_PER_YEAR - cents.year;
        let per_month = price((cents.year / MONTHS_PER_YEAR).round());
        Self {
            price: price(cents.year),
            per_month: text_with("obx_co_per_month", &[("price", &per_month)]),
            saved: (saved > 0.0).then(|| text_with("obx_co_saved", &[("amount", &price(saved))])),
            saving: yearly_saving(std::slice::from_ref(plan)),
            monthly_label: text("obx_co_monthly"),
            yearly_label: text("obx_co_yearly"),
        }
    }
}

impl Trial {
    fn of(days: &str, discount: f64) -> Self {
        let percent = decimal(discount, 2);
        Self {
            banner: text_with("obx_co_trial_banner", &[("days", days)]),
            referral: text_with("obx_co_referral", &[("days", days), ("percent", &percent)]),
            includes: text_with("obx_co_pro_summary_desc", &[("days", days)]),
        }
    }
}

//! The plans, with what each costs and the prices Stripe knows them under.
// Contracts: plans.ts.
use runique::prelude::*;

use base_settings::text;
use guild_core::modules::plan::{FREE, PLAN_ON_SALE, PLANS};

const MONTH: &str = "month";
const YEAR: &str = "year";

/// Whether an interval of [`interval_of`] is a year.
pub fn is_yearly(interval: &str) -> bool {
    interval == YEAR
}

/// How long the free trial lasts, in days.
pub const TRIAL_DAYS: i64 = 15;

/// What a referral code takes off the first invoice, in percent.
pub const REFERRAL_DISCOUNT: i64 = 10;

/// The price of a plan as it is shown, in cents, taxes included.
#[derive(Clone, Copy, Serialize)]
pub struct Price {
    pub month: i64,
    pub year: i64,
}

impl Price {
    /// For an interval of [`interval_of`].
    pub fn of(self, interval: &str) -> i64 {
        if interval == YEAR {
            self.year
        } else {
            self.month
        }
    }
}

pub struct Offer {
    pub key: &'static str,
    pub tagline: &'static str,
    pub description: &'static str,
    /// Shown to every server, not only to those that have it.
    pub is_listed: bool,
    pub price: Option<Price>,
    /// The start of the variables that name its prices at Stripe.
    price_variable: Option<&'static str>,
}

const FORMER: &str = "Ancienne offre, remplacée par Plus.";
const FORMER_OFFER: &str = "Tout le catalogue. Cette offre n'est plus vendue : Plus ouvre exactement la même chose, pour tous les serveurs.";

pub const OFFERS: [Offer; PLANS.len()] = [
    Offer {
        key: FREE,
        tagline: "Tout ce qu'un bot gratuit fait, en mieux.",
        description: "Modération, anti-raid, logs, accueil, niveaux, tickets, giveaways, analytics, notifications YouTube et Twitch : l'essentiel d'un serveur, sans carte bancaire et sans limite de durée.",
        is_listed: true,
        price: None,
        price_variable: None,
    },
    Offer {
        key: PLAN_ON_SALE,
        tagline: "Tout Kotbo, pour tous les serveurs.",
        description: "Le catalogue complet, au même prix quelle que soit la taille du serveur : gestion du staff, IA de modération, site, saisons, clans, économie, serveur MCP, cross-serveur, et les modules ajoutés plus tard.",
        is_listed: true,
        price: Some(Price {
            month: 500,
            year: 3_000,
        }),
        price_variable: Some("STRIPE_PRICE_PLUS"),
    },
    // No longer sold: their prices still tell what the servers that have them pay.
    Offer {
        key: "PRO",
        tagline: FORMER,
        description: FORMER_OFFER,
        is_listed: false,
        price: Some(Price {
            month: 999,
            year: 4_999,
        }),
        price_variable: Some("STRIPE_PRICE_PRO"),
    },
    Offer {
        key: "ULTIMATE",
        tagline: FORMER,
        description: FORMER_OFFER,
        is_listed: false,
        price: Some(Price {
            month: 2_500,
            year: 14_999,
        }),
        price_variable: Some("STRIPE_PRICE_ULTIMATE"),
    },
    Offer {
        key: "CUSTOM",
        tagline: "Un accord convenu avec l'équipe Kotbo.",
        description: "Tout le catalogue, sur des conditions convenues au cas par cas : white-label, partenariat, infrastructure dédiée. Posé par l'équipe Kotbo, jamais souscrit en ligne.",
        is_listed: false,
        price: None,
        price_variable: None,
    },
];

/// The prices of the plans at Stripe, with the plan and the interval of each.
static PRICE_IDS: LazyLock<Vec<(String, &'static str, &'static str)>> = LazyLock::new(|| {
    OFFERS
        .iter()
        .filter_map(|offer| Some((offer.key, offer.price_variable?)))
        .flat_map(|(plan, variable)| {
            [(MONTH, "MONTHLY"), (YEAR, "YEARLY")].map(|(interval, suffix)| {
                let id = text(&format!("{variable}_{suffix}"))?;
                Some((id.trim().to_string(), plan, interval))
            })
        })
        .flatten()
        .collect()
});

pub fn offer_of(plan: &str) -> &'static Offer {
    let known = OFFERS.iter().find(|offer| offer.key == plan);
    known.unwrap_or(&OFFERS[0])
}

/// Whether the plan has a price at Stripe for that interval.
fn has_price(plan: &str, interval: &str) -> bool {
    PRICE_IDS
        .iter()
        .any(|(_, of, each)| *of == plan && *each == interval)
}

/// How often the price `id` is charged; `None` for one we don't sell.
pub fn interval_of(id: &str) -> Option<&'static str> {
    PRICE_IDS
        .iter()
        .find(|(known, ..)| known == id)
        .map(|(.., interval)| *interval)
}

/// Whether the plan is bought online: both its prices must be known.
pub fn is_sold(plan: &str) -> bool {
    plan == PLAN_ON_SALE && has_price(plan, MONTH) && has_price(plan, YEAR)
}

//! `POST /admin/analytics/alerts/save`: when the bot warns its administrators
//! (`administration::analytics::alerts`).
use form_shared::page_form::{Sent, page_form};

page_form!(
    /// The limits the page shows; the route leaves the others as they are.
    AlertLimits,
    "alert_limits",
    &[
        ("churnRateWeeklyPercent", Sent::Number),
        ("trialConversionDropPercent", Sent::Number),
        ("onboardingCompletionMinPercent", Sent::Number),
        ("outOfTierMaxCount", Sent::Number),
    ],
);

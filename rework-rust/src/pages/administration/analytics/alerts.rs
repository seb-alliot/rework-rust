//! `/admin/analytics/alerts`: when the bot warns its administrators, and what it
//! last warned them of.
use runique::{http::request::Request as Page, prelude::*};

use super::{Picked, View, or_note, show as show_view};
use administration_analytics::alerts;
use administration_frame::{
    figures::ZONE,
    visit::Visit,
    writes::{Written as WrittenDown, answer_of_route, drawn_again},
};
use base_web::request::JsonBody;
use dashboard_frame::economy::page_writes::sent_form_values;
use forms_administration::AlertLimits;
use tools::{
    answers::route_answers::read_long_answer_or_say,
    writing::{
        local_dates::{LocalDate, Written},
        translated_texts::{decimal, text, text_with},
    },
};

const TEMPLATE: &str = "pages/administration/analytics/alerts.html";
/// More decimals than a measure has.
const DIGITS: usize = 3;

const TEXTS: &[&str] = &[
    "cns_an_alr_limits",
    "cns_an_alr_limits_about",
    "cns_an_alr_save",
    "cns_an_alr_sent",
    "cns_an_alr_sent_none",
];

/// What `/api/admin/analytics/alerts` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Alerts {
    thresholds: Thresholds,
    recent_alerts: Vec<Sent>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Thresholds {
    churn_rate_weekly_percent: f64,
    trial_conversion_drop_percent: f64,
    onboarding_completion_min_percent: f64,
    out_of_tier_max_count: f64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Sent {
    key: String,
    last_fired_at: DateTime<Utc>,
    last_value: Option<f64>,
}

/// What `pages/administration/analytics/alerts.html` shows.
#[derive(Serialize)]
struct AlertsShown {
    limits: Vec<Limit>,
    sent: Vec<SentShown>,
}

#[derive(Serialize)]
struct Limit {
    name: &'static str,
    label: String,
    hint: String,
    step: &'static str,
    /// As a field of numbers reads it.
    value: String,
}

#[derive(Serialize)]
struct SentShown {
    key: String,
    measured: String,
    date: LocalDate,
}

pub(super) async fn show(visit: Visit, picked: &Picked) -> Response {
    let answer = alerts::read(visit.engine(), visit.admin());
    let mut failure = None;
    let alerts = or_note(
        read_long_answer_or_say::<Alerts>(answer).await,
        &mut failure,
    );
    let shown = alerts.map(AlertsShown::of);
    picked.send(visit, TEMPLATE, TEXTS, failure, shown).await
}

/// `POST /admin/analytics/alerts/save`
pub async fn save(visit: Visit, request: Page) -> Response {
    let written: WrittenDown = async {
        let limits = sent_form_values::<AlertLimits>(&request).await?;
        let route = alerts::save(visit.engine(), visit.admin(), JsonBody(limits));
        answer_of_route(route).await?;
        Ok(text("cns_an_alr_saved"))
    }
    .await;
    let draw = |visit: Visit| async move {
        let Query(asked) = visit.asked();
        show_view(View::Alerts, &asked, visit).await
    };
    drawn_again(visit, &request, View::Alerts.path(), written, draw).await
}

impl Thresholds {
    fn shown(&self) -> Vec<Limit> {
        let limit = |name, label: &str, step, value: f64| Limit {
            name,
            label: text(label),
            hint: text(&format!("{label}_hint")),
            step,
            value: value.to_string(),
        };
        vec![
            limit(
                "churnRateWeeklyPercent",
                "cns_an_alr_churn",
                "0.5",
                self.churn_rate_weekly_percent,
            ),
            limit(
                "trialConversionDropPercent",
                "cns_an_alr_trials",
                "1",
                self.trial_conversion_drop_percent,
            ),
            limit(
                "onboardingCompletionMinPercent",
                "cns_an_alr_setups",
                "1",
                self.onboarding_completion_min_percent,
            ),
            limit(
                "outOfTierMaxCount",
                "cns_an_alr_large",
                "1",
                self.out_of_tier_max_count,
            ),
        ]
    }
}

impl AlertsShown {
    fn of(alerts: Alerts) -> Self {
        let limits = alerts.thresholds.shown();
        Self {
            limits,
            sent: alerts
                .recent_alerts
                .into_iter()
                .map(|alert| {
                    let value = alert.last_value.map(|value| decimal(value, DIGITS));
                    let value = value.unwrap_or_else(|| text("cns_an_alr_unmeasured"));
                    SentShown {
                        key: alert.key,
                        measured: text_with("cns_an_alr_measured", &[("value", &value)]),
                        date: LocalDate::of(&alert.last_fired_at, Written::Precise, &ZONE),
                    }
                })
                .collect(),
        }
    }
}

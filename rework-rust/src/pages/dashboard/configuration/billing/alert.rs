//! `/dashboard/{guild_id}/billing/alert`, as `PaymentAlertBanner.svelte`: a payment that was
//! refused or a card about to expire, said above every page to who sees the billing.
use runique::chrono_tz::Tz;
use runique::{http::request::Request as Page, prelude::*};

use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{Visit, render_page};
use guild_billing::alert;
use tools::{
    answers::route_answers::read_answer,
    page::page_links::link_to,
    writing::{
        clock::day_of_month,
        translated_texts::{text, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/configuration/_payment_alert.html";

/// What `guild_billing::alert` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    alert: Option<Threat>,
    can_manage: bool,
}

#[derive(Deserialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Threat {
    #[serde(rename_all = "camelCase")]
    PaymentFailed {
        reason: String,
        grace_ends_at: Option<DateTime<Utc>>,
        suspended: bool,
        pay_url: Option<String>,
    },
    CardExpiring(Card),
    CardExpired(Card),
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    last4: String,
    exp_month: u32,
    exp_year: i32,
}

/// What `_payment_alert.html` shows.
#[derive(Serialize)]
struct PaymentAlert {
    title: String,
    body: String,
    /// The offer is lost without a payment, or the card no longer works.
    is_urgent: bool,
    can_manage: bool,
    /// The invoice to pay, on a page of Stripe.
    pay_url: Option<String>,
    pay: String,
    change_card: String,
    /// Where the subscription is changed.
    portal: String,
}

pub async fn payment_alert(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let answer: Option<Answer> = read_answer(alert::read_for(&engine, &visit.member)).await;
    let threat = answer.and_then(|answer| Some((answer.alert?, answer.can_manage)));
    let alert = match threat {
        Some((threat, can_manage)) => {
            let zone = visit.timezone(&engine).await?;
            Some(PaymentAlert::of(
                threat,
                can_manage,
                visit.guild_id(),
                &zone,
            ))
        }
        None => None,
    };
    Ok(render_page(request, TEMPLATE, None, "alert", &alert))
}

impl PaymentAlert {
    fn of(threat: Threat, can_manage: bool, guild_id: &str, zone: &Tz) -> Self {
        let is_urgent = !matches!(threat, Threat::CardExpiring(_));
        let (title, body, pay_url) = match threat {
            Threat::PaymentFailed {
                reason,
                grace_ends_at,
                suspended,
                pay_url,
            } => (
                text_with(
                    "bill_alert_failed_title",
                    &[("reason", &reason_of(&reason))],
                ),
                what_follows(suspended, grace_ends_at, zone),
                pay_url,
            ),
            Threat::CardExpiring(card) => {
                (text("bill_alert_card_expiring_title"), card.said(), None)
            }
            Threat::CardExpired(card) => (text("bill_alert_card_expired_title"), card.said(), None),
        };
        Self {
            title,
            body,
            is_urgent,
            can_manage,
            pay_url,
            pay: text("bill_alert_pay"),
            change_card: text("bill_alert_card"),
            portal: link_to(guild_id, "/billing") + "/portal",
        }
    }
}

impl Card {
    fn said(&self) -> String {
        let expiry = format!("{:02}/{}", self.exp_month, self.exp_year);
        text_with(
            "bill_alert_card_desc",
            &[("last4", &self.last4), ("expiry", &expiry)],
        )
    }
}

fn reason_of(reason: &str) -> String {
    text(match reason {
        "insufficient_funds" => "bill_alert_reason_funds",
        "expired_card" => "bill_alert_reason_expired",
        "authentication" => "bill_alert_reason_auth",
        _ => "bill_alert_reason_declined",
    })
}

/// What a refused payment leads to, and when.
fn what_follows(suspended: bool, ends_at: Option<DateTime<Utc>>, zone: &Tz) -> String {
    if suspended {
        return text("bill_alert_suspended");
    }
    let Some(ends_at) = ends_at else {
        return text("bill_alert_pending");
    };
    let ends_at = ends_at.with_timezone(zone);
    let date = format!(
        "{} {}",
        day_of_month(ends_at.date_naive()),
        ends_at.format("%H:%M")
    );
    text_with("bill_alert_grace", &[("date", &date)])
}

//! `GET /api/dashboard/guilds/{guild_id}/billing/alert`: a payment that was refused, or
//! a card about to expire. Nothing of the card goes to the database.
use runique::chrono::{Months, NaiveTime, TimeDelta};
use runique::sea_orm::DerivePartialModel;
use runique::{
    prelude::{tokio::time::timeout, *},
    utils::aliases::ADb,
};

use super::{
    billing_member::BillingMember,
    portal::{card_key, invoice_key},
    stripe::{
        self, StripeError,
        objects::{ChargedSubscription, InvoicedSubscription, PaymentError, PaymentIntent},
    },
};
use base_cache::shared_with_bot::{keep, kept_as};
use base_database::db::now;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_servers::guild;
use guild_core::access::InGuild;

/// How long what is paid for stays open after a refused payment.
const GRACE_DAYS: i64 = 3;
/// A card is spoken of that long before it expires.
const WARNING_DAYS: i64 = 30;
const CARD_KEPT_SECONDS: u64 = 60 * 60;
/// The alert is on every page of the server: Stripe isn't asked at each one.
const INVOICE_KEPT_SECONDS: u64 = 60;
/// The alert does without what Stripe takes longer to say.
const PATIENCE: Duration = Duration::from_secs(8);

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Paying {
    stripe_subscription_id: Option<String>,
    stripe_subscription_status: Option<String>,
    stripe_cancel_at_period_end: bool,
    payment_failed_at: Option<NaiveDateTime>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    alert: Option<Threat>,
    can_manage: bool,
}

#[derive(Serialize)]
#[serde(tag = "kind", rename_all = "snake_case")]
enum Threat {
    #[serde(rename_all = "camelCase")]
    PaymentFailed {
        reason: &'static str,
        grace_ends_at: Option<IsoDate>,
        suspended: bool,
        pay_url: Option<String>,
    },
    CardExpiring(Card),
    CardExpired(Card),
}

/// The card, as the bot keeps it too.
#[derive(Serialize, Deserialize)]
#[serde(rename_all = "camelCase")]
struct Card {
    brand: String,
    last4: String,
    exp_month: u32,
    exp_year: i32,
}

#[derive(Serialize, Deserialize)]
struct KeptCard {
    card: Option<Card>,
}

/// The unpaid invoice: where to pay it, and why the payment was refused.
#[derive(Default, Serialize, Deserialize)]
struct OpenInvoice {
    pay_url: Option<String>,
    refusal: Option<String>,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: BillingMember,
) -> Result<Response, Failure> {
    let mut alert = threat_to(&engine, &member.guild_id).await?;
    // The link opens the invoice: only for who may pay it.
    if !member.can_manage
        && let Some(Threat::PaymentFailed { pay_url, .. }) = &mut alert
    {
        *pay_url = None;
    }
    let can_manage = member.can_manage;
    Ok(Json(Answer { alert, can_manage }).into_response())
}

/// [`read`], for the pages of the server.
pub async fn read_for(engine: &AEngine, member: &InGuild) -> Result<Response, Failure> {
    let member = BillingMember::on_page(engine, member).await?;
    read(Extension(engine.clone()), member).await
}

async fn threat_to(engine: &AEngine, guild_id: &str) -> Result<Option<Threat>, DbErr> {
    let Some(paying) = paying(&engine.db, guild_id).await? else {
        return Ok(None);
    };
    let Some(subscription_id) = paying.stripe_subscription_id.as_deref() else {
        return Ok(None);
    };
    match paying.stripe_subscription_status.as_deref() {
        Some(status @ ("past_due" | "unpaid")) => {
            let invoice = kept_invoice(engine, guild_id, subscription_id).await;
            let grace_ends_at = paying
                .payment_failed_at
                .map(|refused_at| refused_at + TimeDelta::days(GRACE_DAYS));
            Ok(Some(Threat::PaymentFailed {
                reason: reason_of(invoice.refusal.as_deref()),
                suspended: status == "unpaid" || grace_ends_at.is_some_and(|end| end <= now()),
                grace_ends_at: grace_ends_at.map(IsoDate),
                pay_url: invoice.pay_url,
            }))
        }
        Some("active" | "trialing") if !paying.stripe_cancel_at_period_end => {
            Ok(match in_time(charged_card(engine, subscription_id)).await {
                Ok(card) => card.and_then(Card::threat),
                Err(error) => {
                    tracing::warn!(%error, guild_id, "carte illisible");
                    None
                }
            })
        }
        _ => Ok(None),
    }
}

async fn paying(db: &ADb, guild_id: &str) -> Result<Option<Paying>, DbErr> {
    guild::Entity::find_by_id(guild_id)
        .into_partial_model()
        .one(db)
        .await
}

async fn in_time<T>(asked: impl Future<Output = Result<T, StripeError>>) -> Result<T, StripeError> {
    timeout(PATIENCE, asked)
        .await
        .unwrap_or_else(|_| Err(StripeError::Unavailable("réponse trop lente".to_string())))
}

/// The unpaid invoice, asked once a minute. One that can't be read is kept too: the alert
/// stays, without the reason nor the link.
async fn kept_invoice(engine: &AEngine, guild_id: &str, subscription_id: &str) -> OpenInvoice {
    let key = invoice_key(subscription_id);
    if let Some(kept) = kept_as::<OpenInvoice>(engine, &key).await {
        return kept;
    }
    let invoice = in_time(open_invoice(subscription_id))
        .await
        .unwrap_or_else(|error| {
            tracing::warn!(%error, guild_id, "facture impayée illisible");
            OpenInvoice::default()
        });
    keep(engine, &key, &invoice, INVOICE_KEPT_SECONDS).await;
    invoice
}

async fn open_invoice(subscription_id: &str) -> Result<OpenInvoice, StripeError> {
    let path = format!("/subscriptions/{subscription_id}");
    let subscription: InvoicedSubscription =
        stripe::read(&path, &InvoicedSubscription::EXPANDED).await?;
    let invoice = subscription
        .latest_invoice
        .filter(|invoice| invoice.status.as_deref() == Some("open"));
    let Some(invoice) = invoice else {
        return Ok(OpenInvoice::default());
    };
    let refusal = match invoice.last_attempt() {
        Some(attempt) => {
            let path = format!("/payment_intents/{attempt}");
            let attempt: PaymentIntent = stripe::read(&path, &[]).await?;
            attempt.last_payment_error.and_then(PaymentError::why)
        }
        None => None,
    };
    Ok(OpenInvoice {
        refusal,
        pay_url: invoice.hosted_invoice_url,
    })
}

fn reason_of(refusal: Option<&str>) -> &'static str {
    match refusal {
        Some("insufficient_funds") => "insufficient_funds",
        Some("expired_card") => "expired_card",
        Some("authentication_required" | "authentication_not_handled") => "authentication",
        _ => "declined",
    }
}

/// The card the subscription is charged on, asked once an hour.
async fn charged_card(
    engine: &AEngine,
    subscription_id: &str,
) -> Result<Option<Card>, StripeError> {
    // An instance without Stripe has no card to speak of.
    if !stripe::is_configured() {
        return Ok(None);
    }
    let key = card_key(subscription_id);
    if let Some(kept) = kept_as::<KeptCard>(engine, &key).await {
        return Ok(kept.card);
    }
    let path = format!("/subscriptions/{subscription_id}");
    let subscription: ChargedSubscription =
        stripe::read(&path, &ChargedSubscription::EXPANDED).await?;
    let read = KeptCard {
        card: subscription.card().map(|card| Card {
            brand: card.brand,
            last4: card.last4,
            exp_month: card.exp_month,
            exp_year: card.exp_year,
        }),
    };
    keep(engine, &key, &read, CARD_KEPT_SECONDS).await;
    Ok(read.card)
}

impl Card {
    /// A card is good until the end of its month.
    fn threat(self) -> Option<Threat> {
        let month = NaiveDate::from_ymd_opt(self.exp_year, self.exp_month, 1)?;
        let end = month
            .checked_add_months(Months::new(1))?
            .and_time(NaiveTime::MIN);
        let left = end - now();
        if left <= TimeDelta::zero() {
            Some(Threat::CardExpired(self))
        } else {
            (left <= TimeDelta::days(WARNING_DAYS)).then_some(Threat::CardExpiring(self))
        }
    }
}

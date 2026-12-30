//! The customer portal of Stripe: invoices, means of payment, change of plan, end of the
//! subscription. Its address alone is made here.
use runique::prelude::serde_json::json;
use runique::{prelude::*, translation::t};

use super::{
    billing_member::{BillingMember, Manager},
    stripe::{self, objects::PortalSession},
};
use base_auth::{session::Session, signed_in::SignedIn};
use base_redis::shared_with_bot::forget_key;
use base_settings::SETTINGS;
use base_web::{
    limits::rate_limiter,
    request::{GuildInPath, is_from_dashboard},
    response::Failure,
};
use entities_servers::guild;
use guild_core::access::InGuild;

/// Each one is made at Stripe: a button pressed again and again must not make ten.
static OPENINGS: LazyLock<RateLimiter> = LazyLock::new(|| rate_limiter(10, 60));

/// Where the card of a subscription is kept, shared with the bot.
pub(super) fn card_key(subscription_id: &str) -> String {
    format!("billing:card:{subscription_id}")
}

/// Where the unpaid invoice of a subscription is kept.
pub(super) fn invoice_key(subscription_id: &str) -> String {
    format!("billing:open-invoice:{subscription_id}")
}

/// `POST /api/dashboard/guilds/{guild_id}/billing/portal`.
pub async fn open(
    Extension(engine): Extension<AEngine>,
    manager: Manager,
) -> Result<Response, Failure> {
    let url = address_for(&engine, manager).await?;
    Ok(Json(json!({ "url": url })).into_response())
}

/// `POST /api/dashboard/billing/owned/{guild_id}/portal`: the subscription the account
/// pays, on a server it left or the bot isn't in any more.
pub async fn open_owned(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
    Path(path): Path<GuildInPath>,
    headers: HeaderMap,
) -> Result<Response, Failure> {
    if !is_from_dashboard(&headers) {
        let status = StatusCode::FORBIDDEN;
        return Err(Failure::refused(status, &t("api.forbidden_origin")));
    }
    let guild_id = path.guild_id.unwrap_or_default();
    let url = address_of_owned(&engine, &session, &guild_id).await?;
    Ok(Json(json!({ "url": url })).into_response())
}

/// The portal of the server, for its page.
pub async fn address_of_server(engine: &AEngine, member: &InGuild) -> Result<String, Failure> {
    let member = BillingMember::on_page(engine, member).await?;
    address_for(engine, member.managing()?).await
}

async fn address_for(engine: &AEngine, Manager(member): Manager) -> Result<String, Failure> {
    check_opening(member.user_id())?;
    let paying = paying(engine, &member.guild_id).await?;
    let customer = paying.and_then(|paying| Some((paying.customer_id?, paying.subscription_id)));
    let Some((customer_id, subscription_id)) = customer else {
        let why = t("api.billing_never_subscribed");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    portal_of(engine, &member.guild_id, &customer_id, subscription_id).await
}

/// The portal of the server `guild_id` when `session` pays for it; any other account is
/// told the same as for an unknown server.
pub async fn address_of_owned(
    engine: &AEngine,
    session: &Session,
    guild_id: &str,
) -> Result<String, Failure> {
    check_opening(&session.user_id)?;
    let paying = paying(engine, guild_id)
        .await?
        .filter(|paying| paying.payer_id.as_deref() == Some(session.user_id.as_str()));
    let customer = paying.and_then(|paying| Some((paying.customer_id?, paying.subscription_id)));
    let Some((customer_id, subscription_id)) = customer else {
        let why = t("api.billing_none_in_your_name");
        return Err(Failure::refused(StatusCode::NOT_FOUND, &why));
    };
    portal_of(engine, guild_id, &customer_id, subscription_id).await
}

fn check_opening(user_id: &str) -> Result<(), Failure> {
    if !OPENINGS.is_allowed(user_id) {
        let why = t("api.too_many_requests_minute");
        return Err(Failure::refused(StatusCode::TOO_MANY_REQUESTS, &why));
    }
    if !stripe::is_configured() {
        let why = t("api.billing_not_configured");
        return Err(Failure::refused(StatusCode::SERVICE_UNAVAILABLE, &why));
    }
    Ok(())
}

struct Paying {
    payer_id: Option<String>,
    customer_id: Option<String>,
    subscription_id: Option<String>,
}

async fn paying(engine: &AEngine, guild_id: &str) -> Result<Option<Paying>, DbErr> {
    let row: Option<(Option<String>, Option<String>, Option<String>)> =
        guild::Entity::find_by_id(guild_id)
            .select_only()
            .columns([
                guild::Column::BillingOwnerId,
                guild::Column::StripeCustomerId,
                guild::Column::StripeSubscriptionId,
            ])
            .into_tuple()
            .one(&engine.db)
            .await?;
    Ok(row.map(|(payer_id, customer_id, subscription_id)| Paying {
        payer_id,
        customer_id: customer_id.filter(|id| !id.is_empty()),
        subscription_id,
    }))
}

async fn portal_of(
    engine: &AEngine,
    guild_id: &str,
    customer_id: &str,
    subscription_id: Option<String>,
) -> Result<String, Failure> {
    // The card may be changed there, and the invoice paid.
    if let Some(subscription_id) = subscription_id {
        forget_key(engine, &card_key(&subscription_id)).await;
        forget_key(engine, &invoice_key(&subscription_id)).await;
    }
    let back = format!("{}/billing", SETTINGS.dashboard_origin);
    let fields = [("customer", customer_id), ("return_url", back.as_str())];
    match stripe::write::<PortalSession>("/billing_portal/sessions", &fields).await {
        Ok(portal) => {
            tracing::info!(guild_id, "portail client de Stripe ouvert");
            Ok(portal.url)
        }
        Err(error) => {
            tracing::error!(%error, guild_id, "portail client de Stripe impossible à ouvrir");
            // Said as it is: `Failure::refused` would blame a silent bot.
            let why = json!({ "error": t("api.billing_portal_failed") });
            Err(Failure::Refused(StatusCode::BAD_GATEWAY, why))
        }
    }
}

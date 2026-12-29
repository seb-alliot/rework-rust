//! `GET /api/dashboard/guilds/{guild_id}/billing`: the plan of the server, the plans
//! there are, the trial, and what the member offers.
use runique::prelude::*;
use runique::sea_orm::DerivePartialModel;

use super::{
    billing_member::BillingMember,
    gifts::{self, Gift},
    is_alive,
    offers::{OFFERS, Offer, Price, is_sold},
    referral::{self, Referral},
    stripe,
    trial::{self, Trial},
};
use base_discord::server_content::server;
use base_web::response::Failure;
use base_writing::format::IsoDate;
use entities_servers::guild;
use guild_core::{
    access::InGuild,
    modules::plan::{PLAN_ON_SALE, plan_named, plan_title},
};

/// Asked for by contact: shown to every server though it isn't sold online.
const AGREED: &str = "CUSTOM";

#[derive(Default, DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Known {
    plan: String,
    stripe_subscription_id: Option<String>,
    stripe_subscription_status: Option<String>,
    stripe_current_period_end: Option<NaiveDateTime>,
    stripe_cancel_at_period_end: bool,
    access_expires_at: Option<NaiveDateTime>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    /// Whether this instance sells anything.
    enabled: bool,
    plan: &'static str,
    plan_name: &'static str,
    status: Option<String>,
    current_period_end: Option<IsoDate>,
    cancel_at_period_end: bool,
    /// A subscription is attached, even a closed one: it has invoices.
    has_subscription: bool,
    has_live_subscription: bool,
    member_count: Option<i64>,
    eligible_plan: &'static str,
    can_manage: bool,
    is_billing_owner: bool,
    staff_access: bool,
    /// The end of what was offered to a server without a subscription.
    access_expires_at: Option<IsoDate>,
    trial: Trial,
    referral: Referral,
    plans: Vec<PlanCard>,
    gifts_purchased: Vec<Gift>,
    gifts_received: Vec<Gift>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PlanCard {
    key: &'static str,
    name: &'static str,
    tagline: &'static str,
    description: &'static str,
    member_range: Option<MemberRange>,
    price_cents: Option<Price>,
    purchasable: bool,
}

/// The sizes of server a plan is for.
#[derive(Serialize)]
struct MemberRange {
    min: u32,
    max: Option<u32>,
}

impl From<&Offer> for PlanCard {
    fn from(offer: &Offer) -> Self {
        // The plan on sale is for every size.
        let is_on_sale = offer.key == PLAN_ON_SALE;
        Self {
            key: offer.key,
            name: plan_title(offer.key),
            tagline: offer.tagline,
            description: offer.description,
            member_range: is_on_sale.then_some(MemberRange { min: 0, max: None }),
            price_cents: offer.price,
            purchasable: is_sold(offer.key),
        }
    }
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    member: BillingMember,
) -> Result<Response, Failure> {
    let (db, guild_id, user_id) = (&engine.db, member.guild_id.as_str(), member.user_id());
    let known: Option<Known> = guild::Entity::find_by_id(guild_id)
        .into_partial_model()
        .one(db)
        .await?;
    let known = known.unwrap_or_default();
    let has_subscription = known.stripe_subscription_id.is_some();
    let (trial, referral, gifts_purchased, gifts_received) = tokio::try_join!(
        trial::offered(db, guild_id, user_id, has_subscription),
        referral::of_account(db, user_id),
        gifts::offered_by(db, user_id),
        gifts::received_by(db, guild_id),
    )?;
    // Just asked, to let the member in.
    let server = server::server(guild_id).await?;
    let member_count = (*server).as_ref().and_then(|server| server.member_count);

    let plan = plan_named(&known.plan);
    let shown = |offer: &&Offer| offer.is_listed || [AGREED, plan].contains(&offer.key);
    let answer = Answer {
        enabled: stripe::is_configured(),
        plan,
        plan_name: plan_title(plan),
        has_live_subscription: is_alive(known.stripe_subscription_status.as_deref()),
        status: known.stripe_subscription_status,
        current_period_end: known.stripe_current_period_end.map(IsoDate),
        cancel_at_period_end: known.stripe_cancel_at_period_end,
        has_subscription,
        member_count,
        eligible_plan: PLAN_ON_SALE,
        can_manage: member.can_manage,
        is_billing_owner: member.is_payer,
        staff_access: member.is_open_to_staff,
        access_expires_at: known.access_expires_at.map(IsoDate),
        trial,
        referral,
        plans: OFFERS.iter().filter(shown).map(PlanCard::from).collect(),
        gifts_purchased,
        gifts_received,
    };
    Ok(Json(answer).into_response())
}

/// [`read`], for the pages of the server.
pub async fn read_for(engine: &AEngine, member: &InGuild) -> Result<Response, Failure> {
    let member = BillingMember::on_page(engine, member).await?;
    read(Extension(engine.clone()), member).await
}

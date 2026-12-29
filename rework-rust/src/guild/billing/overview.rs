//! `GET /api/dashboard/billing/overview`: every server the account pays for, and what
//! they cost each month. The amounts are those of the catalogue: a discount doesn't show.
use runique::sea_orm::{Condition, DerivePartialModel};
use runique::{prelude::*, utils::aliases::ADb};

use super::{
    is_alive,
    offers::{interval_of, is_yearly, offer_of},
};
use base_auth::{session::Session, signed_in::SignedIn};
use base_discord_people::identities;
use base_web::response::Failure;
use base_writing::{format::IsoDate, name_order::place_of};
use entities_servers::guild;
use entities_support::{guild_network as network, guild_network_member as joined};
use guild_core::modules::plan::{FREE, plan_named, plan_title};

const ICON_SIZE: u16 = 64;

#[derive(DerivePartialModel)]
#[sea_orm(entity = "guild::Entity")]
struct Paid {
    id: String,
    plan: String,
    stripe_price_id: Option<String>,
    stripe_subscription_status: Option<String>,
    stripe_current_period_end: Option<NaiveDateTime>,
    stripe_cancel_at_period_end: bool,
    access_expires_at: Option<NaiveDateTime>,
    stripe_customer_id: Option<String>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    guilds: Vec<PaidServer>,
    total_monthly_cents: i64,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct PaidServer {
    guild_id: String,
    name: String,
    icon_url: Option<String>,
    plan: &'static str,
    plan_name: &'static str,
    status: Option<String>,
    interval: Option<&'static str>,
    /// 0 without a running subscription: nothing is charged.
    amount_cents: i64,
    current_period_end: Option<IsoDate>,
    cancel_at_period_end: bool,
    access_expires_at: Option<IsoDate>,
    network: Option<Network>,
    /// The invoices and the end of the subscription stay reachable, even when the
    /// dashboard of the server doesn't open any more.
    has_portal: bool,
}

#[derive(Serialize)]
struct Network {
    name: String,
    role: String,
}

pub async fn read(
    Extension(engine): Extension<AEngine>,
    SignedIn(session): SignedIn,
) -> Result<Response, Failure> {
    read_for(&engine, &session).await
}

/// [`read`], for the page of the billing.
pub async fn read_for(engine: &AEngine, session: &Session) -> Result<Response, Failure> {
    let (db, user_id) = (&engine.db, session.user_id.as_str());
    let paid: Vec<Paid> = search!(guild::Entity => BillingOwnerId eq user_id)
        .into_select()
        .filter(
            Condition::any()
                .add(guild::Column::Plan.ne(FREE))
                .add(guild::Column::StripeSubscriptionId.is_not_null()),
        )
        .into_partial_model()
        .all(db)
        .await?;
    let ids: Vec<&str> = paid.iter().map(|server| server.id.as_str()).collect();
    let (networks, mut known) = tokio::join!(
        networks_of(db, &ids),
        identities::of_servers(&ids, ICON_SIZE)
    );
    let mut networks = networks?;

    let mut total_monthly_cents = 0;
    let mut guilds: Vec<PaidServer> = Vec::with_capacity(paid.len());
    for server in paid {
        let identity = known.remove(&server.id);
        let network = networks.remove(&server.id);
        let shown = PaidServer::of(server, identity, network);
        // One that ends won't be charged again.
        if !shown.cancel_at_period_end {
            total_monthly_cents += shown.monthly_cents();
        }
        guilds.push(shown);
    }
    guilds.sort_by_cached_key(|server| place_of(&server.name));
    let answer = Answer {
        guilds,
        total_monthly_cents,
    };
    Ok(Json(answer).into_response())
}

/// The network each of the servers `ids` is in, by server.
async fn networks_of(db: &ADb, ids: &[&str]) -> Result<HashMap<String, Network>, DbErr> {
    let joined: Vec<(String, String, String)> = search!(joined::Entity => GuildId in (ids))
        .into_select()
        .inner_join(network::Entity)
        .select_only()
        .column(joined::Column::GuildId)
        .column(joined::Column::Role)
        .column(network::Column::Name)
        .into_tuple()
        .all(db)
        .await?;
    Ok(joined
        .into_iter()
        .map(|(guild_id, role, name)| (guild_id, Network { name, role }))
        .collect())
}

impl PaidServer {
    fn of(
        server: Paid,
        identity: Option<(String, Option<String>)>,
        network: Option<Network>,
    ) -> Self {
        let plan = plan_named(&server.plan);
        let interval = server.stripe_price_id.as_deref().and_then(interval_of);
        let charged = interval.filter(|_| is_alive(server.stripe_subscription_status.as_deref()));
        let amount_cents = charged
            .zip(offer_of(plan).price)
            .map_or(0, |(interval, price)| price.of(interval));
        let (name, icon_url) = identity.unwrap_or_else(|| (server.id.clone(), None));
        Self {
            guild_id: server.id,
            name,
            icon_url,
            plan,
            plan_name: plan_title(plan),
            status: server.stripe_subscription_status,
            interval,
            amount_cents,
            current_period_end: server.stripe_current_period_end.map(IsoDate),
            cancel_at_period_end: server.stripe_cancel_at_period_end,
            access_expires_at: server.access_expires_at.map(IsoDate),
            network,
            has_portal: server.stripe_customer_id.is_some_and(|id| !id.is_empty()),
        }
    }

    /// What it costs each month, to the nearest cent.
    fn monthly_cents(&self) -> i64 {
        if self.interval.is_some_and(is_yearly) {
            (self.amount_cents + 6) / 12
        } else {
            self.amount_cents
        }
    }
}

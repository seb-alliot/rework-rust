//! `/dashboard/{guild_id}/billing`, as `Billing.svelte`: the plan of the
//! server, the plans above it, and every server the member pays for.
//!
//! The page handles neither a card nor an amount: paying, the invoices and
//! changing plan happen on pages Stripe hosts, opened by `payment_pages.rs`. An
//! instance without a Stripe key says so, rather than showing buttons that
//! would fail.
mod after_payment;
mod alert;
mod offers;
mod paid_servers;
mod payment_pages;
mod routes;
mod saved;
mod texts;
mod wording;

use runique::{http::request::Request as Page, prelude::*};

use self::{
    offers::{Offer, offers},
    paid_servers::{PaidServers, paid_servers},
    saved::Overview,
    wording::{Badge, badge, period},
};
use after_payment::{Grown, Thanks, grown, thanks};
use base_web::response::Failure;
use dashboard_frame::{
    layout::page_frame,
    visit::member_visit::{Visit, render_page},
};
use forms_billing::{PlanCheckout, SubscriptionTransfer};
use guild_billing::{overview, status};
use guild_core::user::views::Reachable;
use tools::{
    answers::route_answers::read_answer,
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, decimal, number, text, text_with},
    },
};

pub use self::payment_pages::{buy_plan, open_owned_portal, open_portal, transfer};
/// For the last step of the setup of a server, which offers the same plan.
pub use self::{
    offers::yearly_saving,
    saved::{PlanCard, Price, Status},
    wording::price,
};
pub use routes::routes;

const TEMPLATE: &str = "pages/dashboard/configuration/billing.html";

const PATH: &str = "/billing";

/// The plan of a server that pays nothing.
const FREE: &str = "FREE";

/// `?checkout=`, where Stripe sends back: `success` or `cancelled`.
#[derive(Deserialize)]
pub struct Asked {
    checkout: Option<String>,
}

/// What `pages/dashboard/configuration/billing.html` shows.
#[derive(Serialize)]
struct BillingPage {
    /// Where the forms are sent.
    here: String,
    checkout_form: PlanCheckout,
    transfer_form: SubscriptionTransfer,
    modules: String,
    /// `success` or `cancelled` on the way back from Stripe.
    checkout: Option<&'static str>,
    thanks: Option<Thanks>,
    grown: Option<Grown>,
    /// Which servers the member pays for couldn't be read.
    paid_failed: bool,
    paid: Option<PaidServers>,
    /// `missing` when the plan couldn't be read, `disabled` on an instance without
    /// Stripe, else `shown`.
    state: &'static str,
    current: Option<Current>,
    /// Said above the field of the referral code, the only way to the trial.
    trial: Option<String>,
    /// Why the trial isn't offered, when it isn't.
    trial_refused: Option<String>,
    yearly_saving: Option<String>,
    offers: Vec<Offer>,
    own_code: Option<OwnCode>,
    /// `{server}` is filled by the script with the server picked.
    transfer_question: String,
    text: &'static Texts,
}

#[derive(Serialize)]
struct Current {
    plan_name: String,
    status: Option<Badge>,
    period: Option<String>,
    has_subscription: bool,
    /// The other servers the subscription can move to.
    targets: Vec<Target>,
}

#[derive(Serialize)]
struct Target {
    id: String,
    name: String,
}

/// The member's referral code, to share.
#[derive(Serialize)]
struct OwnCode {
    code: String,
    description: String,
    /// How many servers used it, when any did.
    used: Option<String>,
}

pub async fn billing(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Asked>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let (shell, zone, status, overview) = tokio::join!(
        page_frame::load(&engine, &visit.member, PATH),
        visit.timezone(&engine),
        read_answer::<Status>(status::read_for(&engine, &visit.member)),
        read_answer::<Overview>(overview::read_for(&engine, &visit.member.session)),
    );
    let Some((shell, _)) = shell? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let zone = zone?;
    let id = visit.guild_id();
    let checkout = match asked.checkout.as_deref() {
        Some("success") => Some("success"),
        Some("cancelled") => Some("cancelled"),
        _ => None,
    };
    let just_paid = checkout == Some("success");

    let open: Vec<&str> = shell.guilds.iter().map(|guild| guild.id.as_str()).collect();
    let mut page = BillingPage {
        here: link_to(id, PATH),
        checkout_form: request.form(PlanCheckout::NAME),
        transfer_form: request.form(SubscriptionTransfer::NAME),
        modules: link_to(id, "/modules"),
        checkout,
        thanks: None,
        grown: None,
        paid_failed: overview.is_none(),
        paid: overview
            .as_ref()
            .and_then(|overview| paid_servers(overview, id, &open, &zone)),
        state: "missing",
        current: None,
        trial: None,
        trial_refused: None,
        yearly_saving: None,
        offers: Vec::new(),
        own_code: None,
        transfer_question: format!(
            "{}\n\n{}",
            text("bill_transfer_confirm_title"),
            text("bill_transfer_confirm_desc")
        ),
        text: kept_texts(texts::TEXTS),
    };
    match status {
        Some(status) => {
            page.fill(&engine, &visit, &status, just_paid, &zone)
                .await?
        }
        None if just_paid => {
            page.thanks = Some(Thanks {
                title: text("bill_thanks"),
                body: text("bill_thanks_modules"),
            });
        }
        None => {}
    }
    Ok(render_page(
        request,
        TEMPLATE,
        Some(&shell),
        "billing",
        &page,
    ))
}

impl BillingPage {
    /// What is known of the plan of the server.
    async fn fill(
        &mut self,
        engine: &AEngine,
        visit: &Visit,
        status: &Status,
        just_paid: bool,
        zone: &runique::chrono_tz::Tz,
    ) -> Result<(), Failure> {
        let plan = if status.plan.is_empty() {
            FREE
        } else {
            status.plan.as_str()
        };
        let may_manage = status.can_manage != Some(false);
        if just_paid {
            self.thanks = Some(thanks(status, plan));
        } else {
            self.grown = grown(status, plan);
        }
        if !status.enabled {
            self.state = "disabled";
            return Ok(());
        }
        self.state = "shown";
        let targets = if status.has_live_subscription && may_manage {
            targets(engine, visit).await?
        } else {
            Vec::new()
        };
        self.current = Some(Current {
            plan_name: status.plan_name.clone(),
            status: badge(status.status.as_deref()),
            period: status
                .current_period_end
                .as_ref()
                .map(|end| period(end, status.cancel_at_period_end, zone)),
            has_subscription: status.has_subscription,
            targets,
        });
        self.offer_trial(status, may_manage);
        self.yearly_saving = yearly_saving(&status.plans);
        self.offers = offers(status, plan);
        Ok(())
    }

    /// The trial, or why there is none, and the member's own code.
    fn offer_trial(&mut self, status: &Status, may_manage: bool) {
        let trial_days = status.trial.as_ref().map_or(0, |trial| trial.days);
        let referral = status.referral.as_ref();
        let discount = referral.map_or(0.0, |referral| referral.discount_percent);
        let (days, percent) = (number(trial_days), decimal(discount, 2));
        let offered = [("days", days.as_str()), ("percent", percent.as_str())];
        match &status.trial {
            Some(trial) if trial.available && may_manage => {
                self.trial = Some(text_with("bill_trial_desc", &offered));
            }
            // Explained rather than left out: an administrator who read of free
            // days on the site and sees nothing here must know where it comes from.
            Some(trial) if !trial.available => {
                self.trial_refused = match trial.reason.as_deref() {
                    Some("already_used_by_user") => Some(text("bill_trial_used_by_user")),
                    Some("already_used_by_guild") => Some(text("bill_trial_used_by_guild")),
                    Some("guild_has_subscription") => Some(text("bill_trial_has_subscription")),
                    Some("plan_not_eligible") => Some(text("bill_trial_not_eligible")),
                    _ => None,
                };
            }
            _ => {}
        }
        self.own_code = referral.map(|referral| OwnCode {
            code: referral.code.clone(),
            description: text_with("bill_referral_own_desc", &offered),
            used: (referral.referred > 0).then(|| {
                let count = number(referral.referred);
                text_with("bill_referral_own_count", &[("count", &count)])
            }),
        });
    }
}

/// The servers where the account manages the billing, but this one and the staff's
/// servers.
async fn targets(engine: &AEngine, visit: &Visit) -> Result<Vec<Target>, Failure> {
    let session = &visit.member.session;
    let reachable = Reachable::ask(&engine.db, session, false).await?;
    let guilds = reachable.open_guilds(&engine.db, session).await?;
    let targets = guilds.iter().filter(|guild| {
        guild.billing_access && !guild.is_staff_server && guild.id != visit.guild_id()
    });
    let targets = targets.map(|guild| Target {
        id: guild.id.to_string(),
        name: guild.name.to_string(),
    });
    Ok(targets.collect())
}

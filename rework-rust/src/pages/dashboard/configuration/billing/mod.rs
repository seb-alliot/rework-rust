//! `/dashboard/{guild_id}/billing`, as `Billing.svelte`: the plan of the
//! server, the plans above it, and every server the member pays for.
//!
//! The page handles neither a card nor an amount: paying, the invoices and
//! changing plan happen on pages Stripe hosts, opened by `payment_pages.rs`. An
//! instance without a Stripe key says so, rather than showing buttons that
//! would fail.
mod offers;
mod paid_servers;
mod payment_pages;
mod saved;
mod texts;
mod wording;

use runique::{http::request::Request as Page, prelude::*};

pub use self::payment_pages::{buy_plan, open_owned_portal, open_portal, transfer};

use self::{
    offers::{Offer, offers, yearly_saving},
    paid_servers::{PaidServers, paid_servers},
    saved::{Overview, Status},
    wording::{Badge, badge, period, rank},
};
use crate::{
    common::response::Failure,
    formulaires::billing::{PlanCheckout, SubscriptionTransfer},
    pages::dashboard::{
        layout::page_frame,
        shared::{
            member_visit::{Visit, render_page},
            page_links::link_to,
            translated_texts::{Texts, decimal, number, text, text_with, texts},
        },
    },
    user::views::Reachable,
};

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
    /// The bot didn't say which servers the member pays for.
    paid_failed: bool,
    paid: Option<PaidServers>,
    /// `missing` when the bot didn't answer, `disabled` on an instance without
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
    text: Texts,
}

/// Said on the way back from a payment that went through.
#[derive(Serialize)]
struct Thanks {
    title: String,
    body: String,
}

/// The server outgrew the sizes of its plan: the plan made for it is offered
/// instead of blocking anything.
#[derive(Serialize)]
struct Grown {
    body: String,
    button: String,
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
    let Some((shell, _)) = page_frame::load(&engine, &visit.member, PATH).await? else {
        return Ok(StatusCode::NOT_FOUND.into_response());
    };
    let id = visit.guild_id();
    let zone = visit.timezone(&engine).await?;
    let (status, overview) = tokio::join!(
        visit.ask_bot::<Status>("/billing"),
        visit.ask_bot_at::<Overview>("/api/dashboard/billing/overview"),
    );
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
        text: texts(texts::TEXTS),
    };
    let Some(status) = status else {
        if just_paid {
            page.thanks = Some(Thanks {
                title: text("bill_thanks"),
                body: text("bill_thanks_modules"),
            });
        }
        return Ok(render_page(
            request,
            TEMPLATE,
            Some(&shell),
            "billing",
            &page,
        ));
    };
    let plan = if status.plan.is_empty() {
        FREE
    } else {
        status.plan.as_str()
    };
    let may_manage = status.can_manage != Some(false);
    if just_paid {
        page.thanks = Some(thanks(&status, plan));
    } else {
        page.grown = grown(&status, plan);
    }
    if !status.enabled {
        page.state = "disabled";
        return Ok(render_page(
            request,
            TEMPLATE,
            Some(&shell),
            "billing",
            &page,
        ));
    }
    page.state = "shown";

    // The servers where the account manages the billing, but this one and the
    // staff's servers.
    let targets = if status.has_live_subscription && may_manage {
        let session = &visit.member.session;
        let reachable = Reachable::ask(&engine.db, session, false).await?;
        reachable
            .open_guilds(&engine.db, session)
            .await?
            .iter()
            .filter(|guild| guild.billing_access && !guild.is_staff_server && guild.id != id)
            .map(|guild| Target {
                id: guild.id.to_string(),
                name: guild.name.to_string(),
            })
            .collect()
    } else {
        Vec::new()
    };
    page.current = Some(Current {
        plan_name: status.plan_name.clone(),
        status: badge(status.status.as_deref()),
        period: status
            .current_period_end
            .as_ref()
            .map(|end| period(end, status.cancel_at_period_end, &zone)),
        has_subscription: status.has_subscription,
        targets,
    });

    let trial_days = status.trial.as_ref().map_or(0, |trial| trial.days);
    let discount = status
        .referral
        .as_ref()
        .map_or(0.0, |referral| referral.discount_percent);
    let (days, percent) = (number(trial_days), decimal(discount, 2));
    let offered = [("days", days.as_str()), ("percent", percent.as_str())];
    match &status.trial {
        Some(trial) if trial.available && may_manage => {
            page.trial = Some(text_with("bill_trial_desc", &offered));
        }
        // Explained rather than left out: an administrator who read of free
        // days on the site and sees nothing here must know where it comes from.
        Some(trial) if !trial.available => {
            page.trial_refused = match trial.reason.as_deref() {
                Some("already_used_by_user") => Some(text("bill_trial_used_by_user")),
                Some("already_used_by_guild") => Some(text("bill_trial_used_by_guild")),
                Some("guild_has_subscription") => Some(text("bill_trial_has_subscription")),
                Some("plan_not_eligible") => Some(text("bill_trial_not_eligible")),
                _ => None,
            };
        }
        _ => {}
    }
    page.yearly_saving = yearly_saving(&status.plans);
    page.offers = offers(&status, plan);
    page.own_code = status.referral.as_ref().map(|referral| OwnCode {
        code: referral.code.clone(),
        description: text_with("bill_referral_own_desc", &offered),
        used: (referral.referred > 0).then(|| {
            text_with(
                "bill_referral_own_count",
                &[("count", &number(referral.referred))],
            )
        }),
    });
    Ok(render_page(
        request,
        TEMPLATE,
        Some(&shell),
        "billing",
        &page,
    ))
}

/// What the plan just paid for brings, and the one thing to do next.
fn thanks(status: &Status, plan: &str) -> Thanks {
    let paid = status
        .plans
        .iter()
        .find(|card| card.key == plan && card.key != FREE);
    let soon = text("bill_thanks_modules");
    match paid {
        Some(paid) => Thanks {
            title: text_with("bill_thanks_plan", &[("plan", &paid.name)]),
            body: format!("{} {soon}", paid.description),
        },
        None => Thanks {
            title: text("bill_thanks"),
            body: soon,
        },
    }
}

/// `None` unless a living subscription is on a plan smaller than the one made
/// for the size of the server.
fn grown(status: &Status, plan: &str) -> Option<Grown> {
    let eligible = status.eligible_plan.as_deref()?;
    if !status.has_live_subscription || rank(eligible) <= rank(plan) {
        return None;
    }
    let current = status.plans.iter().find(|card| card.key == plan)?;
    let next = status.plans.iter().find(|card| card.key == eligible)?;
    current.member_range.as_ref()?;
    let outgrown = match status.member_count {
        Some(members) => text_with(
            "bill_grown_members",
            &[("members", &number(members)), ("plan", &current.name)],
        ),
        None => text_with("bill_grown_no_count", &[("plan", &current.name)]),
    };
    let made_for = text_with(
        "bill_grown_next",
        &[("plan", &next.name), ("description", &next.description)],
    );
    Some(Grown {
        body: format!("{outgrown} {made_for}"),
        button: text_with("bill_switch_to_plan", &[("plan", &next.name)]),
    })
}

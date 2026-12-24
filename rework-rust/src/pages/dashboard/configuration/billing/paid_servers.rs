//! Every server the member pays for, whichever is open, and their monthly sum.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{
    saved::{Overview, Paid},
    wording::{Badge, badge, long_day, period, price},
};
use pages_core::dashboard::shared::{
    page::page_links::link_to,
    writing::translated_texts::{number, text, text_with},
};

#[derive(Serialize)]
pub struct PaidServers {
    description: String,
    total: String,
    rows: Vec<Row>,
}

#[derive(Serialize)]
struct Row {
    guild_id: String,
    name: String,
    icon_url: Option<String>,
    plan_name: String,
    status: Option<Badge>,
    network: Option<String>,
    /// Kotbo is no longer there, or the member left: its dashboard doesn't open.
    is_unreachable: bool,
    period: Option<String>,
    amount: Option<String>,
    /// `per month` or `per year`, after the amount.
    per: String,
    /// `current`, `open` (its own billing page), `portal` (Stripe's, opened
    /// without the dashboard) or `none`.
    action: &'static str,
    href: String,
}

/// `None` when the member pays for nothing. `open` are the servers whose
/// dashboard the member may open, `here` the one that is.
pub fn paid_servers(
    overview: &Overview,
    here: &str,
    open: &[&str],
    zone: &Tz,
) -> Option<PaidServers> {
    if overview.guilds.is_empty() {
        return None;
    }
    Some(PaidServers {
        description: text_with(
            "bill_all_desc",
            &[("count", &number(overview.guilds.len() as i64))],
        ),
        total: price(overview.total_monthly_cents),
        rows: overview
            .guilds
            .iter()
            .map(|paid| paid_server_row(paid, here, open, zone))
            .collect(),
    })
}

fn paid_server_row(paid: &Paid, here: &str, open: &[&str], zone: &Tz) -> Row {
    let is_open = open.contains(&paid.guild_id.as_str());
    let action = if paid.guild_id == here {
        "current"
    } else if is_open {
        "open"
    } else if paid.has_portal {
        "portal"
    } else {
        "none"
    };
    let ends = paid
        .current_period_end
        .as_ref()
        .map(|end| period(end, paid.cancel_at_period_end, zone));
    Row {
        guild_id: paid.guild_id.clone(),
        name: paid.name.clone(),
        icon_url: paid.icon_url.clone(),
        plan_name: paid.plan_name.clone(),
        status: badge(paid.status.as_deref()),
        network: paid.network.as_ref().map(|network| network.name.clone()),
        is_unreachable: !is_open,
        period: ends.or_else(|| {
            paid.access_expires_at
                .as_ref()
                .map(|end| long_day(end, zone))
        }),
        amount: (paid.amount_cents > 0.0).then(|| price(paid.amount_cents)),
        per: text(if paid.interval.as_deref() == Some("year") {
            "bill_all_per_year"
        } else {
            "bill_all_per_month"
        }),
        action,
        href: link_to(&paid.guild_id, "/billing"),
    }
}

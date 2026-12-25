//! `GET /api/admin/analytics/revenue`: what servers pay each month, what was
//! collected, and what made it change.
use runique::prelude::Serialize;
use std::collections::BTreeMap;

use runique::prelude::serde_json::{Value, json};
use runique::{prelude::*, utils::aliases::ADb};

use super::{Admin, Asked, Period, average, compares, paris_day, sum_of};
use base::common::{web::response::Failure, writing::format::iso_date};
use entities_measures::{
    acquisition_event as event, analytics_daily_snapshot as snapshot, billing_invoice as invoice,
    guild_lifecycle as lifecycle,
};
use guild_core::modules::plan::{FREE, plan_named};

const UPGRADED: &str = "plan_upgraded";
const DOWNGRADED: &str = "plan_downgraded";
const PAID: &str = "paid";
const MOST_INVOICES: u64 = 15;

/// How many servers pay, and what they pay each month.
#[derive(Clone, Copy, Default, Serialize)]
#[serde(rename_all = "camelCase")]
struct Paying {
    count: i64,
    mrr_cents: i64,
}

impl Paying {
    fn add(&mut self, count: i64, mrr_cents: i64) {
        self.count += count;
        self.mrr_cents += mrr_cents;
    }
}

/// A day of the curve.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct Day {
    pub date_key: String,
    pub mrr_cents: i64,
    pub collected_cents: i64,
    pub paying_count: i64,
}

/// The days of the period, as each night's snapshot counted them.
pub(super) async fn days(db: &ADb, period: &Period) -> Result<Vec<Day>, DbErr> {
    let kept: Vec<(String, Value)> = snapshot::Entity::find()
        .select_only()
        .columns([snapshot::Column::DateKey, snapshot::Column::Metrics])
        .filter(snapshot::Column::Dimension.eq("global"))
        .filter(snapshot::Column::Bucket.eq(""))
        .filter(snapshot::Column::DateKey.between(paris_day(period.from), paris_day(period.to)))
        .order_by_asc(snapshot::Column::DateKey)
        .into_tuple()
        .all(db)
        .await?;
    let days = kept.into_iter().map(|(date_key, metrics)| Day {
        date_key,
        mrr_cents: cents(&metrics["mrrCents"]),
        collected_cents: cents(&metrics["collectedCents"]),
        paying_count: cents(&metrics["paying"]),
    });
    Ok(days.collect())
}

/// A whole number of a JSON, 0 without one.
fn cents(number: &Value) -> i64 {
    number.as_f64().unwrap_or(0.0) as i64
}

fn collected(from: NaiveDateTime, to: NaiveDateTime) -> Select<invoice::Entity> {
    invoice::Entity::find()
        .filter(invoice::Column::Status.eq(PAID))
        .filter(invoice::Column::PaidAt.between(from, to))
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedLastInvoice {
    pub id: String,
    pub guild_id: Option<String>,
    pub plan: String,
    pub interval: Option<String>,
    pub status: String,
    pub amount_paid_cents: i32,
    pub paid_at: Option<String>,
}

async fn last_invoices(db: &ADb) -> Result<Vec<ListedLastInvoice>, DbErr> {
    type Row = (
        String,
        Option<String>,
        String,
        Option<String>,
        String,
        i32,
        Option<NaiveDateTime>,
    );
    let last: Vec<Row> = invoice::Entity::find()
        .select_only()
        .columns([
            invoice::Column::Id,
            invoice::Column::GuildId,
            invoice::Column::Plan,
            invoice::Column::Interval,
            invoice::Column::Status,
            invoice::Column::AmountPaidCents,
            invoice::Column::PaidAt,
        ])
        .order_by_desc(invoice::Column::IssuedAt)
        .limit(MOST_INVOICES)
        .into_tuple()
        .all(db)
        .await?;
    let last = last
        .into_iter()
        .map(
            |(id, guild_id, plan, interval, status, paid, paid_at)| ListedLastInvoice {
                id,
                guild_id,
                plan,
                interval,
                status,
                amount_paid_cents: paid,
                paid_at: paid_at.as_ref().map(iso_date),
            },
        );
    Ok(last.collect())
}

/// `?from=&to=&compare=previous`.
pub async fn read(
    Extension(engine): Extension<AEngine>,
    _: Admin,
    Query(asked): Query<Asked>,
) -> Result<Response, Failure> {
    let db = &engine.db;
    let period = Period::asked(&asked)?;
    let (from, to) = (period.from, period.to);
    let paying = lifecycle::Entity::find()
        .select_only()
        .columns([lifecycle::Column::Plan, lifecycle::Column::Interval])
        .column_as(lifecycle::Column::GuildId.count(), "servers")
        .column_as(lifecycle::Column::MrrCents.sum(), "cents")
        .filter(lifecycle::Column::Plan.ne(FREE))
        .filter(lifecycle::Column::ChurnedAt.is_null())
        .group_by(lifecycle::Column::Plan)
        .group_by(lifecycle::Column::Interval)
        .into_tuple::<(String, Option<String>, i64, i64)>()
        .all(db);
    let new = lifecycle::Entity::find()
        .filter(lifecycle::Column::FirstPaidAt.between(from, to))
        .filter(lifecycle::Column::Plan.ne(FREE));
    let lost = lifecycle::Entity::find().filter(lifecycle::Column::ChurnedAt.between(from, to));
    let moves = event::Entity::find()
        .select_only()
        .columns([event::Column::Step, event::Column::Metadata])
        .filter(event::Column::Step.is_in([UPGRADED, DOWNGRADED]))
        .filter(event::Column::OccurredAt.between(from, to))
        .into_tuple::<(String, Option<Value>)>()
        .all(db);
    let (paying, collected_cents, series, new_cents, churn_cents, moves, invoices) = tokio::try_join!(
        paying,
        sum_of(db, collected(from, to), invoice::Column::AmountPaidCents),
        days(db, &period),
        sum_of(db, new, lifecycle::Column::MrrCents),
        sum_of(db, lost, lifecycle::Column::MrrCents),
        moves,
        last_invoices(db),
    )?;

    let mut all = Paying::default();
    let (mut monthly, mut yearly) = (Paying::default(), Paying::default());
    // Plans no longer sold only show while a server still has one.
    let mut by_plan: BTreeMap<&str, Paying> =
        BTreeMap::from([("PLUS", Paying::default()), ("CUSTOM", Paying::default())]);
    for (plan, interval, servers, cents) in &paying {
        let interval = match interval.as_deref() {
            Some("year") => &mut yearly,
            _ => &mut monthly,
        };
        interval.add(*servers, *cents);
        by_plan
            .entry(plan_named(plan))
            .or_default()
            .add(*servers, *cents);
        all.add(*servers, *cents);
    }
    let moved = |step: &str| -> i64 {
        let moves = moves.iter().filter(|(moved, _)| moved == step);
        let worth = moves.filter_map(|(_, metadata)| metadata.as_ref());
        worth.map(|metadata| cents(&metadata["mrrCents"])).sum()
    };
    let (expansion_cents, contraction_cents) = (moved(UPGRADED), moved(DOWNGRADED));
    let start_cents = series.first().map_or(all.mrr_cents, |day| day.mrr_cents);
    let explained = start_cents + new_cents + expansion_cents - contraction_cents - churn_cents;

    let mut answer = json!({
        "mrrCents": all.mrr_cents,
        "arrCents": all.mrr_cents * 12,
        "arpaCents": average(all.mrr_cents, all.count),
        "collectedCents": collected_cents,
        "payingGuilds": all.count,
        "series": series,
        "waterfall": {
            "mrrStartCents": start_cents,
            "newCents": new_cents,
            "expansionCents": expansion_cents,
            "contractionCents": contraction_cents,
            "churnCents": churn_cents,
            "reactivationCents": 0,
            "residualCents": all.mrr_cents - explained,
            "mrrEndCents": all.mrr_cents,
        },
        "byInterval": { "month": monthly, "year": yearly },
        "byPlan": by_plan,
        "recentInvoices": invoices,
    });
    if compares(&asked) {
        let before = collected(period.previous_from, from);
        let before = sum_of(db, before, invoice::Column::AmountPaidCents).await?;
        answer["comparison"] = json!({
            "mrrCentsDelta": 0,
            "collectedCentsDelta": collected_cents - before,
            "payingGuildsDelta": 0,
        });
    }
    Ok(Json(answer).into_response())
}

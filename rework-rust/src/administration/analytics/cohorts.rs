//! `GET /api/admin/analytics/revenue/cohorts`: of the servers that first paid
//! the same month, how many still do each month after.
use runique::prelude::Serialize;
use std::collections::BTreeMap;

use chrono::{Datelike, Months};
use runique::{prelude::*, utils::aliases::ADb};

use super::{Admin, percent};
use base::common::web::response::Failure;
use entities_measures::guild_lifecycle as lifecycle;

const MOST_COHORTS: usize = 12;
/// A cohort is followed from its own month to the same one a year later.
pub(super) const LAST_PERIOD: u32 = 12;

/// A server that paid: until when, and what it pays each month.
type Payer = (Option<NaiveDateTime>, i64);

/// What is left of a cohort a month.
pub(super) struct Left {
    pub servers: i64,
    pub cents: i64,
}

pub(super) struct Cohort {
    pub month: String,
    pub servers: i64,
    pub cents: i64,
    /// `None` for the months still to come.
    pub periods: Vec<Option<Left>>,
}

fn first_of_month(date: NaiveDate) -> NaiveDate {
    date.with_day(1).unwrap_or(date)
}

fn cents_of<'a>(payers: impl Iterator<Item = &'a Payer>) -> i64 {
    payers.map(|(_, cents)| cents).sum()
}

fn cohort(month: NaiveDate, payers: &[Payer], today: NaiveDate) -> Cohort {
    let periods = (0..=LAST_PERIOD).map(|period| {
        let shown = month.checked_add_months(Months::new(period))?;
        if shown > today {
            return None;
        }
        // Counted at the end of the month.
        let end = month.checked_add_months(Months::new(period + 1))?;
        let end = end.and_hms_opt(0, 0, 0)?;
        let left: Vec<&Payer> = payers
            .iter()
            .filter(|(lost_at, _)| lost_at.is_none_or(|lost_at| lost_at >= end))
            .collect();
        Some(Left {
            servers: left.len() as i64,
            cents: cents_of(left.into_iter()),
        })
    });
    Cohort {
        month: month.format("%Y-%m").to_string(),
        servers: payers.len() as i64,
        cents: cents_of(payers.iter()),
        periods: periods.collect(),
    }
}

pub(super) async fn count(db: &ADb) -> Result<Vec<Cohort>, DbErr> {
    let paid: Vec<(NaiveDateTime, Option<NaiveDateTime>, i32)> = lifecycle::Entity::find()
        .select_only()
        .columns([
            lifecycle::Column::FirstPaidAt,
            lifecycle::Column::ChurnedAt,
            lifecycle::Column::MrrCents,
        ])
        .filter(lifecycle::Column::FirstPaidAt.is_not_null())
        .into_tuple()
        .all(db)
        .await?;
    let mut by_month: BTreeMap<NaiveDate, Vec<Payer>> = BTreeMap::new();
    for (paid_at, lost_at, cents) in paid {
        let month = first_of_month(paid_at.date());
        let payer = (lost_at, i64::from(cents));
        by_month.entry(month).or_default().push(payer);
    }
    let today = Utc::now().date_naive();
    let older = by_month.len().saturating_sub(MOST_COHORTS);
    let cohorts = by_month.iter().skip(older);
    Ok(cohorts
        .map(|(month, payers)| cohort(*month, payers, today))
        .collect())
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ShownCohort<'a> {
    pub cohort_month: &'a str,
    pub initial_guilds: i64,
    pub initial_mrr_cents: i64,
    pub periods: Vec<ListedCohort>,
}

#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
pub struct ListedCohort {
    pub period_index: usize,
    pub retained_pct: Option<f64>,
    pub retention_rate: f64,
    pub retained_mrr_pct: Option<f64>,
    pub active_count: Option<i64>,
    pub mrr_cents: Option<i64>,
}

impl Cohort {
    fn shown(&self) -> ShownCohort<'_> {
        let periods = self.periods.iter().enumerate();
        let periods: Vec<_> = periods
            .map(|(period, left)| {
                let share = left
                    .as_ref()
                    .map(|left| percent(left.servers, self.servers));
                ListedCohort {
                    period_index: period,
                    retained_pct: share,
                    retention_rate: share.unwrap_or(0.0),
                    retained_mrr_pct: left.as_ref().map(|left| percent(left.cents, self.cents)),
                    active_count: left.as_ref().map(|left| left.servers),
                    mrr_cents: left.as_ref().map(|left| left.cents),
                }
            })
            .collect();
        ShownCohort {
            cohort_month: &self.month,
            initial_guilds: self.servers,
            initial_mrr_cents: self.cents,
            periods,
        }
    }
}

#[derive(Serialize)]
pub struct CohortsAnswer<'a> {
    pub cohorts: Vec<ShownCohort<'a>>,
}

pub async fn read(Extension(engine): Extension<AEngine>, _: Admin) -> Result<Response, Failure> {
    let cohorts = count(&engine.db).await?;
    let cohorts: Vec<_> = cohorts.iter().map(Cohort::shown).collect();
    Ok(Json(CohortsAnswer { cohorts }).into_response())
}

//! How a lottery sells: when, which offers, to whom, and what one member
//! bought, for the staff to answer them.
mod bot_answers;
mod member_sheet;

use runique::chrono::{TimeDelta, Timelike};
use runique::chrono_tz::Tz;
use runique::prelude::*;
use std::hash::Hash;

use super::{answer::Lottery, labels::Labels};
use bot_answers::{Slot, Stats};
use dashboard_frame::visit::member_visit::Visit;
use guild_lotteries::sales;
use member_sheet::Lookup;
use tools::{
    answers::route_answers::{path_with, read_answer},
    figures::{
        charts::{Chart, Kind, Plot, Series},
        tiles::BarShare,
    },
    writing::translated_texts::{day_and_time, decimal, number, short_day, text, text_with},
};

const COLOR: &str = "var(--series-1)";

/// Sold over a longer time, the tickets are counted by day.
const LONGEST_BY_HOUR: TimeDelta = TimeDelta::hours(48);

const HOURS: usize = 24;

/// As `components/lotteries/sales.html` takes it.
#[derive(Serialize)]
pub struct SalesPage<'a> {
    id: &'a str,
    title: &'a str,
    /// `None` when it can't be read.
    figures: Option<Figures>,
    lookup: Lookup,
}

/// Without charts, nothing was sold yet.
#[derive(Serialize)]
struct Figures {
    tickets: String,
    purchases: String,
    participants: String,
    coins: String,
    coins_label: String,
    over_time: Option<Curve>,
    by_hour: Option<Curve>,
    offers: Vec<BarShare>,
    buyers: Vec<BuyerRow>,
    items: Vec<String>,
}

#[derive(Serialize)]
struct Curve {
    title: String,
    /// The best moment.
    highest: Option<String>,
    chart: Chart,
}

#[derive(Serialize)]
struct BuyerRow {
    name: String,
    avatar_url: Option<String>,
    detail: String,
}

pub struct SalesReader<'a> {
    pub visit: &'a Visit,
    pub labels: &'a Labels<'a>,
    pub lottery: &'a Lottery,
    pub zone: Tz,
}

impl<'a> SalesReader<'a> {
    pub async fn page(self, member: Option<&str>) -> SalesPage<'a> {
        let (stats, lookup) = tokio::join!(
            read_answer::<Stats>(async {
                let id = path_with("lottery_id", &self.lottery.id)?;
                sales::read(self.visit.engine(), self.visit.member.clone(), id).await
            }),
            self.lookup(member.unwrap_or_default().trim()),
        );
        SalesPage {
            id: &self.lottery.id,
            title: &self.lottery.title,
            figures: stats.map(|stats| self.figures(stats)),
            lookup,
        }
    }

    fn figures(&self, stats: Stats) -> Figures {
        Figures {
            tickets: number(stats.tickets),
            purchases: number(stats.purchases),
            participants: number(stats.participants),
            coins: number(stats.revenue.coins),
            coins_label: text_with("lot_stats_coins", &[("currency", &self.labels.currency)]),
            over_time: self.over_time(&stats.timeline),
            by_hour: self.by_hour(&stats.timeline),
            offers: stats
                .offers
                .iter()
                .map(|sold| {
                    let percent = percent_of(sold.tickets, stats.tickets).round() as i64;
                    BarShare {
                        label: self.labels.offer(&sold.offer),
                        value_label: text_with(
                            "lot_stats_offer_line",
                            &[
                                ("tickets", &number(sold.tickets)),
                                ("purchases", &number(sold.purchases)),
                                ("share", &percent.to_string()),
                            ],
                        ),
                        percent,
                    }
                })
                .collect(),
            buyers: stats
                .top_buyers
                .into_iter()
                .map(|buyer| {
                    let chance = decimal(percent_of(buyer.tickets, stats.tickets), 1);
                    BuyerRow {
                        detail: text_with(
                            "lot_stats_buyer_line",
                            &[("tickets", &number(buyer.tickets)), ("chance", &chance)],
                        ),
                        name: buyer.name.unwrap_or(buyer.user_id),
                        avatar_url: buyer.avatar_url,
                    }
                })
                .collect(),
            items: stats
                .revenue
                .items
                .iter()
                .map(|item| self.labels.item(&item.item_id, item.quantity))
                .collect(),
        }
    }

    /// From the first sale to the last one, the quiet times included.
    fn over_time(&self, timeline: &[Slot]) -> Option<Curve> {
        let (first, last) = (timeline.first()?.hour, timeline.last()?.hour);
        let is_by_hour = last - first <= LONGEST_BY_HOUR;
        let mut names = Vec::new();
        let mut sold = Vec::new();
        if is_by_hour {
            let tickets = tickets_by(timeline, |slot| slot.hour);
            let mut hour = first;
            while hour <= last {
                names.push(day_and_time(&hour, &self.zone));
                sold.push(tickets.get(&hour).copied().unwrap_or_default());
                hour += TimeDelta::hours(1);
            }
        } else {
            let day_of = |date: &DateTime<Utc>| date.with_timezone(&self.zone).date_naive();
            let tickets = tickets_by(timeline, |slot| day_of(&slot.hour));
            let (first, last) = (day_of(&first), day_of(&last));
            for day in first.iter_days().take_while(|day| *day <= last) {
                names.push(short_day(&day.to_string()));
                sold.push(tickets.get(&day).copied().unwrap_or_default());
            }
        }
        let highest = highest_of(&sold).map(|at| {
            text_with(
                "lot_stats_peak",
                &[("moment", &names[at]), ("tickets", &number(sold[at]))],
            )
        });
        Some(Curve {
            title: text(if is_by_hour {
                "lot_stats_by_hour"
            } else {
                "lot_stats_by_day"
            }),
            highest,
            chart: tickets_sold(names, &sold),
        })
    }

    /// Every day together.
    fn by_hour(&self, timeline: &[Slot]) -> Option<Curve> {
        let mut sold = [0; HOURS];
        for slot in timeline {
            sold[slot.hour.with_timezone(&self.zone).hour() as usize] += slot.tickets;
        }
        let best = highest_of(&sold)?;
        let at = |name, hour: usize| text_with(name, &[("hour", &hour.to_string())]);
        let names = (0..HOURS).map(|hour| at("lot_stats_hour", hour)).collect();
        Some(Curve {
            title: text("lot_stats_hours_heading"),
            highest: Some(at("lot_stats_best_hour", best)),
            chart: tickets_sold(names, &sold),
        })
    }
}

fn percent_of(part: i64, whole: i64) -> f64 {
    if whole <= 0 {
        0.0
    } else {
        part as f64 / whole as f64 * 100.0
    }
}

/// The tickets sold in each moment `moment_of` gives.
fn tickets_by<Moment: Eq + Hash>(
    timeline: &[Slot],
    moment_of: impl Fn(&Slot) -> Moment,
) -> HashMap<Moment, i64> {
    let mut tickets = HashMap::new();
    for slot in timeline {
        *tickets.entry(moment_of(slot)).or_default() += slot.tickets;
    }
    tickets
}

/// Where the highest value is, the first one if there are several; `None` when
/// they are all zero.
fn highest_of(values: &[i64]) -> Option<usize> {
    let highest = *values.iter().max().filter(|highest| **highest > 0)?;
    values.iter().position(|value| *value == highest)
}

/// Bars, a `name` for each number of tickets.
pub fn tickets_sold(names: Vec<String>, tickets: &[i64]) -> Chart {
    Plot {
        color: COLOR,
        names,
        series: vec![Series {
            label: text("lot_stat_tickets"),
            kind: Kind::Main,
            values: tickets.iter().map(|sold| Some(*sold as f64)).collect(),
        }],
        range: None,
        has_bars: true,
        written: &|value| number(value.round() as i64),
    }
    .draw()
}

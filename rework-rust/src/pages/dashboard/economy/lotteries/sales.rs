//! How a lottery sells: when, which offers, to whom, and what one member
//! bought, for the staff to answer them.
use chrono::{TimeDelta, Timelike};
use chrono_tz::Tz;
use runique::prelude::serde_json::json;
use runique::prelude::*;

use super::{
    answer::{Lottery, Offer},
    labels::Labels,
};
use crate::common::format::is_discord_id;
use crate::guild::lotteries::{member_purchases, sales};
use crate::guild::members::search;
use crate::pages::dashboard::shared::route_answers::{path_of, path_with, query_in, read_answer};
use crate::pages::dashboard::shared::{
    charts::{Chart, Kind, Plot, Series},
    form_choices,
    member_visit::Visit,
    translated_texts::{day_and_time, decimal, number, short_day, text, text_with},
};

const COLOR: &str = "var(--series-1)";
/// Sold over a longer time, the tickets are counted by day.
const LONGEST_BY_HOUR: TimeDelta = TimeDelta::hours(48);
const HOURS: usize = 24;
/// How many members a name can lead to.
const MOST_FOUND: usize = 8;

/// `/lotteries/{id}/stats`, as the bot answers it.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Stats {
    tickets: i64,
    purchases: i64,
    participants: i64,
    /// The hours when something was sold, in order.
    timeline: Vec<Slot>,
    offers: Vec<SoldOffer>,
    top_buyers: Vec<Buyer>,
    revenue: Revenue,
}

#[derive(Deserialize)]
struct Slot {
    hour: DateTime<Utc>,
    tickets: i64,
}

#[derive(Deserialize)]
struct SoldOffer {
    offer: Offer,
    tickets: i64,
    purchases: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Buyer {
    user_id: String,
    tickets: i64,
    name: Option<String>,
    avatar_url: Option<String>,
}

#[derive(Deserialize)]
struct Revenue {
    coins: i64,
    items: Vec<PaidItem>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct PaidItem {
    item_id: String,
    quantity: i64,
}

/// `/lotteries/{id}/members/{member}`, as the bot answers it.
#[derive(Deserialize)]
struct Sheet {
    tickets: i64,
    purchases: Vec<Purchase>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Purchase {
    tickets: i64,
    offer: Option<Offer>,
    status: String,
    created_at: DateTime<Utc>,
    #[serde(default)]
    refunded: bool,
}

/// `/members/search`, as the bot answers it.
#[derive(Deserialize)]
struct Search {
    members: Vec<Found>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    id: String,
    username: Option<String>,
    display_name: Option<String>,
    avatar_url: Option<String>,
}

/// As `components/lotteries/sales.html` takes it.
#[derive(Serialize)]
pub struct SalesPage {
    id: String,
    title: String,
    close: String,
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
    offers: Vec<Share>,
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

/// As `components/analytics/bar_list.html` takes it.
#[derive(Serialize)]
struct Share {
    label: String,
    value_label: String,
    percent: i64,
}

#[derive(Serialize)]
struct BuyerRow {
    name: String,
    avatar_url: Option<String>,
    detail: String,
    href: String,
}

/// What a member bought, or the members a name leads to.
#[derive(Serialize)]
struct Lookup {
    asked: String,
    found: Vec<BuyerRow>,
    sheet: Option<MemberSheet>,
    /// What went wrong, or that there is nothing.
    message: Option<String>,
}

#[derive(Serialize)]
struct MemberSheet {
    title: String,
    purchases: Vec<PurchaseRow>,
}

#[derive(Serialize)]
struct PurchaseRow {
    date: String,
    offer: String,
    status: String,
    tone: &'static str,
    is_refunded: bool,
}

pub struct SalesReader<'a> {
    pub visit: &'a Visit,
    pub labels: &'a Labels<'a>,
    pub lottery: &'a Lottery,
    /// The address of the page, and the one the sales are left for.
    pub address: &'a str,
    pub close: String,
    pub zone: Tz,
}

impl SalesReader<'_> {
    pub async fn page(self, member: Option<&str>) -> SalesPage {
        let (stats, lookup) = tokio::join!(
            read_answer::<Stats>(async {
                let id = path_with("lottery_id", &self.lottery.id)?;
                sales::read(self.visit.engine(), self.visit.member.clone(), id).await
            }),
            self.lookup(member.unwrap_or_default().trim()),
        );
        SalesPage {
            id: self.lottery.id.clone(),
            title: self.lottery.title.clone(),
            figures: stats.map(|stats| self.figures(stats)),
            lookup,
            close: self.close,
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
                    Share {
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
                        href: self.member_address(&buyer.user_id),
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
            let mut hour = first;
            while hour <= last {
                names.push(day_and_time(&hour, &self.zone));
                sold.push(tickets_when(timeline, |slot| slot.hour == hour));
                hour += TimeDelta::hours(1);
            }
        } else {
            let day_of = |date: &DateTime<Utc>| date.with_timezone(&self.zone).date_naive();
            let (first, last) = (day_of(&first), day_of(&last));
            for day in first.iter_days().take_while(|day| *day <= last) {
                names.push(short_day(&day.to_string()));
                sold.push(tickets_when(timeline, |slot| day_of(&slot.hour) == day));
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
        let hour_of = |slot: &Slot| slot.hour.with_timezone(&self.zone).hour() as usize;
        let sold: Vec<_> = (0..HOURS)
            .map(|hour| tickets_when(timeline, |slot| hour_of(slot) == hour))
            .collect();
        let best = highest_of(&sold)?;
        let at = |name, hour: usize| text_with(name, &[("hour", &hour.to_string())]);
        let names = (0..HOURS).map(|hour| at("lot_stats_hour", hour)).collect();
        Some(Curve {
            title: text("lot_stats_hours_heading"),
            highest: Some(at("lot_stats_best_hour", best)),
            chart: tickets_sold(names, &sold),
        })
    }

    fn member_address(&self, member: &str) -> String {
        format!(
            "{}?stats={}&member={member}#member",
            self.address, self.lottery.id
        )
    }

    async fn lookup(&self, asked: &str) -> Lookup {
        let mut lookup = Lookup {
            asked: asked.to_owned(),
            found: Vec::new(),
            sheet: None,
            message: None,
        };
        if asked.is_empty() {
            return lookup;
        }
        if is_discord_id(asked) {
            match self.sheet(asked).await {
                Ok(sheet) => lookup.sheet = Some(sheet),
                Err(message) => lookup.message = Some(text(message)),
            }
            return lookup;
        }
        let path = format!(
            "/members/search?q={}&limit={MOST_FOUND}&page=1",
            urlencoding::encode(asked)
        );
        match read_answer::<Search>(async {
            search::read(
                self.visit.engine(),
                self.visit.member.clone(),
                query_in(&path)?,
            )
            .await
        })
        .await
        {
            None => lookup.message = Some(text("lot_member_error")),
            Some(search) if search.members.is_empty() => {
                lookup.message = Some(text("member_search_no_results"));
            }
            Some(search) => {
                let members = search.members.into_iter().take(MOST_FOUND);
                lookup.found = members.map(|member| self.found(member)).collect();
            }
        }
        lookup
    }

    fn found(&self, member: Found) -> BuyerRow {
        let href = self.member_address(&member.id);
        let username = member.username.unwrap_or_default();
        BuyerRow {
            detail: if username.is_empty() {
                member.id.clone()
            } else {
                format!("@{username}")
            },
            name: member
                .display_name
                .or((!username.is_empty()).then_some(username))
                .unwrap_or(member.id),
            avatar_url: member.avatar_url,
            href,
        }
    }

    /// The name of the message to show when there is nothing to list.
    async fn sheet(&self, id: &str) -> Result<MemberSheet, &'static str> {
        let ids = [id];
        let (sheet, names) = tokio::join!(
            read_answer::<Sheet>(async {
                let buyer = path_of(json!({
                    "lottery_id": self.lottery.id,
                    "user_id": id,
                }))?;
                member_purchases::read(self.visit.engine(), self.visit.member.clone(), buyer).await
            }),
            form_choices::members(self.visit, &ids),
        );
        let sheet = sheet.ok_or("lot_member_error")?;
        if sheet.tickets == 0 && sheet.purchases.is_empty() {
            return Err("lot_member_none");
        }
        let name = names
            .get(id)
            .map_or(id, |identity| identity.display_name.as_str());
        let tickets = text_with("lot_member_tickets", &[("tickets", &number(sheet.tickets))]);
        Ok(MemberSheet {
            title: format!("{name} · {tickets}"),
            purchases: sheet
                .purchases
                .iter()
                .map(|purchase| self.purchase(purchase))
                .collect(),
        })
    }

    fn purchase(&self, purchase: &Purchase) -> PurchaseRow {
        let (status, tone) = match purchase.status.as_str() {
            "PAID" => ("lot_member_status_paid", "success"),
            "PENDING" => ("lot_member_status_pending", "warning"),
            _ => ("lot_member_status_rejected", "danger"),
        };
        PurchaseRow {
            date: day_and_time(&purchase.created_at, &self.zone),
            offer: match &purchase.offer {
                Some(offer) => self.labels.offer(offer),
                None => text_with(
                    "lot_member_offer_unreadable",
                    &[("tickets", &number(purchase.tickets))],
                ),
            },
            status: text(status),
            tone,
            is_refunded: purchase.refunded,
        }
    }
}

fn percent_of(part: i64, whole: i64) -> f64 {
    if whole <= 0 {
        0.0
    } else {
        part as f64 / whole as f64 * 100.0
    }
}

fn tickets_when(timeline: &[Slot], is_counted: impl Fn(&Slot) -> bool) -> i64 {
    let counted = timeline.iter().filter(|slot| is_counted(slot));
    counted.map(|slot| slot.tickets).sum()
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

//! What the sales of the last days come to, and those to check.
use runique::prelude::*;

use super::{
    address_of,
    answer::{self, People},
    names::{Reader, coins},
};
use base_web::response::Failure;
use dashboard_frame::{people::shown_members::ShownMember, visit::member_visit::Visit};
use guild_economy::marketplace::statistics as route;
use tools::{
    answers::route_answers::{query_in, read_answer},
    figures::{
        charts::{Chart, Kind, Plot, Series},
        measures::PageTab,
    },
    page::page_links::query_of,
    writing::translated_texts::{number, short_day, signed, text, text_with},
};

/// The first one is the usual one, which the address leaves out.
const PERIODS: [u64; 2] = [7, 30];
const COLOR: &str = "var(--series-1)";

#[derive(Serialize)]
pub struct Statistics {
    periods: Vec<PageTab>,
    /// Said when the sales are more than what is read.
    truncated: Option<String>,
    sales: String,
    volume: String,
    tax: String,
    /// `None` without any sale.
    details: Option<Details>,
    pairs: Vec<Pair>,
    prices: Vec<FarPrice>,
}

#[derive(Serialize)]
struct Details {
    daily: Chart,
    items: Vec<TopItem>,
    sellers: Vec<TopSeller>,
}

#[derive(Serialize)]
struct TopItem {
    name: String,
    sold: String,
    price: String,
    trend: String,
}

#[derive(Serialize)]
struct TopSeller {
    member: ShownMember,
    volume: String,
    sales: String,
}

/// Two members who often trade together.
#[derive(Serialize)]
struct Pair {
    members: [ShownMember; 2],
    label: String,
}

#[derive(Serialize)]
struct FarPrice {
    seller: ShownMember,
    buyer: ShownMember,
    label: String,
    date: String,
}

/// `None` when they can't be read.
pub async fn load(visit: &Visit, reader: &Reader<'_>, days: Option<&str>) -> Option<Statistics> {
    let query = query_of(&[("days", days.unwrap_or_default())]);
    let found = read_answer::<answer::Statistics>(async {
        let period = query_in(&format!("/marketplace/stats{query}"))?;
        Ok::<_, Failure>(route::read(visit.engine(), visit.member.clone(), period).await)
    })
    .await?;
    let people = &found.members;
    let has_sales = found.sales > 0;
    Some(Statistics {
        periods: periods(visit.guild_id(), found.days),
        truncated: found
            .truncated
            .then(|| text_with("mar_stats_truncated", &[("count", &number(found.sales))])),
        sales: number(found.sales),
        volume: number(found.volume),
        tax: number(found.tax),
        details: has_sales.then(|| Details {
            daily: volume_by_day(&found.daily),
            items: found.top_items.iter().map(top_item).collect(),
            sellers: top_sellers(&found.top_sellers, reader, people),
        }),
        pairs: pairs(&found.suspicious_pairs, reader, people),
        prices: far_prices(&found.suspicious_prices, reader, people),
    })
}

fn periods(guild_id: &str, shown: u64) -> Vec<PageTab> {
    let here = address_of(guild_id, "stats");
    let link = |days: u64| {
        let written = days.to_string();
        let asked = if days == PERIODS[0] { "" } else { &written };
        PageTab {
            label: text_with("mar_period_days", &[("days", &written)]),
            icon: "",
            href: format!("{here}{}", query_of(&[("days", asked)])),
            active: days == shown,
        }
    };
    PERIODS.into_iter().map(link).collect()
}

fn volume_by_day(days: &[answer::Day]) -> Chart {
    let volumes = days.iter().map(|day| Some(day.volume as f64));
    Plot {
        color: COLOR,
        names: days.iter().map(|day| short_day(&day.date)).collect(),
        series: vec![Series {
            label: text("mar_daily_title"),
            kind: Kind::Main,
            values: volumes.collect(),
        }],
        range: None,
        has_bars: true,
        written: &|volume| coins(volume.round() as i64),
    }
    .draw()
}

fn top_item(sold: &answer::TopItem) -> TopItem {
    TopItem {
        name: sold.copy.shown_name(),
        sold: text_with("mar_top_item_sold", &[("count", &number(sold.quantity))]),
        price: coins(sold.unit_price),
        trend: match sold.trend_percent {
            Some(percent) => text_with("mar_trend", &[("percent", &signed(percent))]),
            None => text("mar_trend_new"),
        },
    }
}

fn top_sellers(
    sellers: &[answer::TopSeller],
    reader: &Reader<'_>,
    people: &People,
) -> Vec<TopSeller> {
    let sellers = sellers.iter().map(|seller| TopSeller {
        member: reader.member(&seller.user_id, people),
        volume: coins(seller.volume),
        sales: text_with("mar_sales_count", &[("count", &seller.sales.to_string())]),
    });
    sellers.collect()
}

fn pairs(pairs: &[answer::OftenTogether], reader: &Reader<'_>, people: &People) -> Vec<Pair> {
    let pairs = pairs.iter().map(|pair| Pair {
        members: pair
            .member_ids
            .each_ref()
            .map(|id| reader.member(id, people)),
        label: text_with(
            "mar_suspicious_pair",
            &[
                ("count", &pair.sales.to_string()),
                ("amount", &coins(pair.volume)),
            ],
        ),
    });
    pairs.collect()
}

fn far_prices(sales: &[answer::FarPrice], reader: &Reader<'_>, people: &People) -> Vec<FarPrice> {
    let sales = sales.iter().map(|sale| FarPrice {
        seller: reader.member(&sale.seller_id, people),
        buyer: reader.member(&sale.buyer_id, people),
        label: text_with(
            "mar_suspicious_price",
            &[
                ("item", &sale.copy.shown_name()),
                ("price", &coins(sale.unit_price)),
                ("median", &coins(sale.median_price)),
            ],
        ),
        date: reader.day(&sale.created_at),
    });
    sales.collect()
}

//! What the last lotteries drawn took from the economy and gave back, and who
//! plays the most.
use chrono_tz::Tz;
use runique::prelude::*;

use super::{labels::Labels, sales::tickets_sold};
use pages_core::dashboard::shared::{
    figures::charts::Chart,
    writing::translated_texts::{day, number, text_with},
};

/// The most lotteries the bot counts.
const COUNTED: u32 = 20;

/// `/lotteries/overview`, as the bot answers it.
#[derive(Deserialize)]
pub struct Totals {
    lotteries: i64,
    tickets: i64,
    participants: i64,
    coins: Coins,
    /// The oldest first.
    trend: Vec<Drawn>,
    regulars: Vec<Regular>,
}

#[derive(Deserialize)]
struct Coins {
    spent: i64,
    awarded: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Drawn {
    title: String,
    drawn_at: DateTime<Utc>,
    tickets: i64,
    participants: i64,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Regular {
    user_id: String,
    name: Option<String>,
    avatar_url: Option<String>,
    lotteries: i64,
    tickets: i64,
    wins: i64,
}

/// As `components/lotteries/overview.html` takes it.
#[derive(Serialize)]
pub struct Overview {
    is_empty: bool,
    scope: String,
    lotteries: String,
    tickets: String,
    participants: String,
    coins: String,
    coins_label: String,
    /// What the economy won or lost.
    balance: String,
    awarded: String,
    chart: Chart,
    /// The latest first.
    trend: Vec<TrendRow>,
    regulars: Vec<RegularRow>,
}

#[derive(Serialize)]
struct TrendRow {
    title: String,
    detail: String,
}

#[derive(Serialize)]
struct RegularRow {
    name: String,
    avatar_url: Option<String>,
    detail: String,
}

impl Overview {
    pub fn of(totals: Totals, labels: &Labels, zone: &Tz) -> Self {
        let currency = labels.currency.as_str();
        let amount = |name, amount: i64| {
            text_with(name, &[("amount", &number(amount)), ("currency", currency)])
        };
        let Coins { spent, awarded } = totals.coins;
        let (names, sold): (Vec<_>, Vec<_>) = totals
            .trend
            .iter()
            .map(|drawn| (day(&drawn.drawn_at, zone), drawn.tickets))
            .unzip();
        Self {
            is_empty: totals.lotteries == 0,
            scope: text_with("lot_overview_scope", &[("count", &COUNTED.to_string())]),
            lotteries: number(totals.lotteries),
            tickets: number(totals.tickets),
            participants: number(totals.participants),
            coins: number(spent),
            coins_label: text_with("lot_stats_coins", &[("currency", currency)]),
            balance: match spent - awarded {
                0 => text_with("lot_overview_net_even", &[("currency", currency)]),
                removed @ 1.. => amount("lot_overview_net_removed", removed),
                added => amount("lot_overview_net_added", -added),
            },
            awarded: text_with(
                "lot_overview_coins_detail",
                &[("awarded", &number(awarded)), ("currency", currency)],
            ),
            chart: tickets_sold(names, &sold),
            trend: totals
                .trend
                .into_iter()
                .rev()
                .map(|drawn| TrendRow {
                    detail: text_with(
                        "lot_overview_trend_line",
                        &[
                            ("date", &day(&drawn.drawn_at, zone)),
                            ("tickets", &number(drawn.tickets)),
                            ("participants", &number(drawn.participants)),
                        ],
                    ),
                    title: drawn.title,
                })
                .collect(),
            regulars: totals
                .regulars
                .into_iter()
                .map(|regular| RegularRow {
                    detail: text_with(
                        "lot_overview_regular_line",
                        &[
                            ("lotteries", &number(regular.lotteries)),
                            ("tickets", &number(regular.tickets)),
                            ("wins", &number(regular.wins)),
                        ],
                    ),
                    name: regular.name.unwrap_or(regular.user_id),
                    avatar_url: regular.avatar_url,
                })
                .collect(),
        }
    }
}

//! The servers behind a figure, twenty by twenty, beside the statistics.
use runique::prelude::*;

use super::segments;
use crate::{
    analytics::{
        Picked,
        wording::{count_of, euros},
    },
    layout::{
        figures::{ZONE, discord_image},
        visit::Visit,
    },
};
use kotbo_administration::analytics::servers;
use pages_core::dashboard::shared::{
    answers::route_answers::read_long_answer_or_say,
    page::page_links::query_of,
    people::initial_avatars::initial_of,
    writing::{
        local_dates::{DatedText, LocalDate, Written},
        translated_texts::{number, text, text_with},
    },
};

const SHOWN: &str = "20";
const FREE: &str = "FREE";

/// What `/api/admin/analytics/guilds` answers.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Answer {
    guilds: Vec<Server>,
    total: i64,
    total_pages: u32,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Server {
    guild_id: String,
    name: String,
    #[serde(default)]
    icon: Option<String>,
    plan: String,
    mrr_cents: i64,
    member_count: Option<i64>,
    source: Option<String>,
    first_paid_at: Option<DateTime<Utc>>,
}

/// `components/admin/server_drawer.html`.
#[derive(Serialize)]
pub struct ServerDrawer {
    title: String,
    failure: Option<String>,
    /// How many they are in all.
    count: String,
    servers: Vec<Line>,
    /// `None` when a page holds them all.
    pages: Option<Pages>,
}

#[derive(Serialize)]
struct Line {
    id: String,
    name: String,
    initial: String,
    icon: Option<String>,
    about: String,
    since: Option<DatedText>,
    plan: String,
    tone: &'static str,
    recurring: String,
}

#[derive(Serialize)]
struct Pages {
    said: String,
    previous: Option<String>,
    next: Option<String>,
}

impl ServerDrawer {
    /// The address of the page with the servers of `bucket` beside it.
    pub(crate) fn link(picked: &Picked, bucket: &str, page: u32) -> String {
        let page = if page > 1 {
            page.to_string()
        } else {
            String::new()
        };
        let opened = query_of(&[("open", bucket), ("page", &page)]);
        format!("{}{}", picked.link(), opened.replacen('?', "&", 1))
    }

    pub(crate) async fn read(
        visit: &Visit,
        picked: &Picked,
        bucket: &str,
        page: Option<&str>,
    ) -> Self {
        let page = page.and_then(|page| page.parse::<u32>().ok());
        let page = page.filter(|page| *page > 0).unwrap_or(1);
        let asks: HashMap<String, String> = [
            ("dimension", picked.by),
            ("bucket", bucket),
            ("page", &page.to_string()),
            ("limit", SHOWN),
        ]
        .into_iter()
        .map(|(name, asked)| (name.to_string(), asked.to_string()))
        .collect();
        let answer = servers::read(visit.engine(), visit.admin(), Query(asks));
        let answer = read_long_answer_or_say::<Answer>(answer).await;
        let name = segments::name_of(bucket).unwrap_or_else(|| text("cns_an_srv_blank"));
        let title = text_with("cns_an_srv_title", &[("name", &name)]);
        let answer = match answer {
            Ok(answer) => answer,
            Err(why) => {
                return Self {
                    title,
                    failure: Some(why),
                    count: String::new(),
                    servers: Vec::new(),
                    pages: None,
                };
            }
        };
        let last = answer.total_pages;
        let at = |page: u32| Self::link(picked, bucket, page);
        Self {
            title,
            failure: None,
            count: count_of(answer.total, "cns_result"),
            servers: answer.guilds.into_iter().map(Line::of).collect(),
            pages: (last > 1).then(|| Pages {
                said: text_with(
                    "cns_an_srv_page",
                    &[
                        ("n", &number(i64::from(page))),
                        ("total", &number(i64::from(last))),
                    ],
                ),
                previous: (page > 1).then(|| at(page - 1)),
                next: (page < last).then(|| at(page + 1)),
            }),
        }
    }
}

impl Line {
    fn of(server: Server) -> Self {
        let name = if server.name.is_empty() {
            server.guild_id.clone()
        } else {
            server.name
        };
        let members = number(server.member_count.unwrap_or(0));
        let members = text_with("cns_members_count", &[("n", &members)]);
        let since = server.first_paid_at.as_ref();
        Self {
            initial: initial_of(&name),
            name,
            icon: discord_image(server.icon.as_deref()),
            about: match server.source.filter(|source| !source.is_empty()) {
                Some(source) => format!("{members} · {source}"),
                None => members,
            },
            since: since.map(|date| {
                DatedText::of("cns_an_srv_since", LocalDate::of(date, Written::Day, &ZONE))
            }),
            tone: if server.plan == FREE {
                "neutral"
            } else {
                "primary"
            },
            plan: server.plan,
            recurring: text_with(
                "cns_an_srv_by_month",
                &[("amount", &euros(server.mrr_cents))],
            ),
            id: server.guild_id,
        }
    }
}

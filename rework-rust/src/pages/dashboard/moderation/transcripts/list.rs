//! The list of the transcripts, filtered as one writes.
use runique::{http::request::Request as Page, prelude::*};

use super::{
    PATH,
    bot_answers::{Item, Listed},
    desk::Desk,
    show_part,
};
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::Visit;
use runique::urlencoding::encode;
use tools::{
    page::page_links::link_to,
    writing::translated_texts::{date_and_time, text, text_with},
};

const PAGE_SIZE: usize = 30;

/// The most the bot gives at once.
const MOST_AT_ONCE: usize = 100;

const MOST_SHOWN: usize = 3000;

const KINDS: [(&str, &str); 3] = [
    ("logs", "tl_kind_logs"),
    ("messages", "tl_kind_messages"),
    ("ticket", "tl_kind_ticket"),
];

/// What the fields of `transcripts_tab` send.
#[derive(Default, Deserialize)]
#[serde(default)]
pub struct Filters {
    zone: String,
    q: String,
    kind: String,
    from: String,
    to: String,
    /// How many are shown, once more were asked for.
    shown: Option<usize>,
}

/// As `transcripts_tab` and `transcript_list` take it.
#[derive(Serialize)]
pub struct ShownList {
    list_address: String,
    new_address: String,
    may_write: bool,
    is_unread: bool,
    is_filtered: bool,
    count: String,
    total: String,
    rows: Vec<Row>,
    more_address: Option<String>,
}

#[derive(Serialize)]
struct Row {
    address: String,
    title: Option<String>,
    about: String,
    kind: String,
    is_shared: bool,
}

/// `GET /logs/transcripts/list`
pub async fn transcript_list(
    Extension(engine): Extension<AEngine>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let filters: Filters = request.query().unwrap_or_default();
    let desk = Desk::open(&engine, &visit).await?;
    let list = ShownList::ask(&desk, &filters).await;
    Ok(show_part(request, "list", list))
}

impl Filters {
    /// As the bot takes them.
    fn query(&self, desk: &Desk<'_>) -> String {
        let is_kind = KINDS.iter().any(|(kind, _)| *kind == self.kind);
        let asked = [
            ("q", Some(self.q.trim().to_string())),
            ("kind", is_kind.then(|| self.kind.clone())),
            ("from", desk.instant(&self.from, &self.zone)),
            ("to", desk.instant(&self.to, &self.zone)),
        ];
        asked
            .into_iter()
            .filter_map(|(name, value)| Some((name, value.filter(|value| !value.is_empty())?)))
            .fold(String::new(), |mut query, (name, value)| {
                query.push('&');
                query.push_str(name);
                query.push('=');
                query.push_str(&encode(&value));
                query
            })
    }
}

impl ShownList {
    pub async fn ask(desk: &Desk<'_>, filters: &Filters) -> Self {
        let query = filters.query(desk);
        let wanted = filters.shown.unwrap_or(PAGE_SIZE);
        let wanted = wanted.clamp(PAGE_SIZE, MOST_SHOWN);
        let listed = read(desk, &query, wanted).await;
        let list_address = link_to(desk.guild_id(), &format!("{PATH}/list"));
        let is_unread = listed.is_none();
        let (items, total) = listed.map_or((Vec::new(), 0), |listed| (listed.items, listed.total));
        let shown = items.len();
        let has_more = i64::try_from(shown).is_ok_and(|shown| shown < total) && shown < MOST_SHOWN;
        Self {
            more_address: has_more.then(|| format!("{list_address}?shown={}", shown + PAGE_SIZE)),
            list_address,
            new_address: link_to(desk.guild_id(), &format!("{PATH}/new")),
            may_write: desk.may_write,
            is_unread,
            is_filtered: !query.is_empty(),
            count: count_of(total),
            total: text_with(
                "tl_list_total",
                &[("shown", &shown.to_string()), ("total", &total.to_string())],
            ),
            rows: items.into_iter().map(|item| Row::of(item, desk)).collect(),
        }
    }
}

/// The `wanted` first ones; `None` when the bot doesn't give them.
async fn read(desk: &Desk<'_>, query: &str, wanted: usize) -> Option<Listed> {
    let mut listed = Listed {
        items: Vec::new(),
        total: 0,
    };
    while listed.items.len() < wanted {
        let offset = listed.items.len();
        let limit = Ord::min(wanted - offset, MOST_AT_ONCE);
        let path = format!("/transcripts?limit={limit}&offset={offset}{query}");
        let page: Listed = desk.visit.ask_bot(&path).await?;
        let is_last = page.items.len() < limit;
        listed.total = page.total;
        listed.items.extend(page.items);
        if is_last {
            break;
        }
    }
    Some(listed)
}

fn count_of(total: i64) -> String {
    if total == 1 {
        text("tls_list_count_one")
    } else {
        text_with("tls_list_count", &[("count", &total.to_string())])
    }
}

impl Row {
    fn of(item: Item, desk: &Desk<'_>) -> Self {
        let named = KINDS.iter().find(|(kind, _)| *kind == item.kind);
        Self {
            address: desk.address_of(&item.id),
            about: about(&item, desk),
            kind: named.map_or_else(|| item.kind.clone(), |(_, label)| text(label)),
            title: item.title,
            is_shared: item.shared,
        }
    }
}

/// `#general · 21/12/2026 18:30 → 21/12/2026 19:10 · 48 entrées`
fn about(item: &Item, desk: &Desk<'_>) -> String {
    let zone = &desk.clock.zone;
    let channel = item.channel_name.as_ref().filter(|name| !name.is_empty());
    let period = match (&item.start_time, &item.end_time) {
        (Some(start), Some(end)) => {
            format!(
                "{} → {}",
                date_and_time(start, zone),
                date_and_time(end, zone)
            )
        }
        _ => date_and_time(&item.created_at, zone),
    };
    let count = item.message_count.to_string();
    let size = text_with("tl_entry_count", &[("count", &count)]);
    let parts = [
        channel.map(|name| format!("#{name}")),
        Some(period),
        Some(size),
    ];
    parts.into_iter().flatten().collect::<Vec<_>>().join(" · ")
}

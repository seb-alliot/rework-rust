//! The tickets another bot left: the channels are read by batches, ticked, then taken
//! over by batches. Each answer has the form of the next batch, which htmx sends as soon
//! as it is in the page; `ticket_import.js` stops it when the window is closed.
use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{Value, from_value, json},
        *,
    },
};

use super::super::{PATH, texts};
use base_web::{request::JsonBody, response::Failure};
use dashboard_frame::{
    staff::answers::{answer_of_write, sent_fields, sent_form_and_values},
    visit::{
        member_visit::{OwnVisit, Visit, render_page},
        opened_page::OpenedPage,
    },
};
use guild_core::access::Own;
use guild_tickets::{
    foreign_tickets,
    formulaires::{ForeignTicketSearch, ForeignTickets},
};
use tools::{
    forms::htmx_forms::{refused, telling_script},
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const PART: &str = "pages/dashboard/staff/_ticket_import_step.html";
/// What the template calls it.
const NAME: &str = "step";
/// What the route takes at once.
const BATCH: usize = 5;
/// Heard by `ticket_import.js` once all of them went through.
const DONE: &str = "kotbo:foreign-tickets-taken";

/// What was found in a batch of channels.
#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Found {
    candidates: Vec<Candidate>,
    unreadable: usize,
    total: usize,
    /// `None` once all of them are read.
    next_offset: Option<usize>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct Candidate {
    channel_id: String,
    channel_name: String,
    category_name: Option<String>,
    status: String,
    opener_name: String,
    bot_name: Option<String>,
    confident: bool,
}

/// What was taken over in a batch.
#[derive(Deserialize)]
struct Taken {
    imported: usize,
    failed: Vec<String>,
}

/// What `PART` shows.
#[derive(Default, Serialize)]
struct Step {
    here: String,
    /// Said while there are channels left.
    progress: String,
    lines: Vec<Line>,
    search: Option<Search>,
    taking: Option<Taking>,
    text: Option<&'static Texts>,
}

#[derive(Serialize)]
struct Line {
    id: String,
    name: String,
    about: String,
    status: String,
    is_sure: bool,
}

/// Where the search is.
#[derive(Serialize)]
struct Search {
    categories: String,
    next: Option<usize>,
    found: usize,
    unreadable: usize,
    /// Said at the end, when some can't be read.
    warning: String,
}

/// What is left to take over.
#[derive(Serialize)]
struct Taking {
    channels: String,
    categories: String,
    posts_panel: bool,
    keeps_transcripts: bool,
    total: usize,
    imported: usize,
    failed: usize,
    /// Said if it stops here.
    done: String,
}

impl From<Candidate> for Line {
    fn from(found: Candidate) -> Self {
        let label = match found.status.as_str() {
            "OPEN" => Some("ti_status_open"),
            "CLAIMED" => Some("ti_status_claimed"),
            "CLOSED" => Some("ti_status_closed"),
            _ => None,
        };
        let about = [Some(found.opener_name), found.category_name, found.bot_name];
        let about: Vec<String> = about
            .into_iter()
            .flatten()
            .filter(|word| !word.is_empty())
            .collect();
        Self {
            id: found.channel_id,
            name: found.channel_name,
            about: about.join(" · "),
            status: label.map_or(found.status, text),
            is_sure: found.confident,
        }
    }
}

/// The number the form sent as `name`, 0 without any.
fn count_in(sent: &StrMap, name: &str) -> usize {
    sent.get(name)
        .and_then(|sent| sent.trim().parse().ok())
        .unwrap_or_default()
}

/// The list sent as `name`, as a hidden field sends it again.
fn list_in(sent: &StrMap, name: &str) -> String {
    sent.get(name).cloned().unwrap_or_default()
}

fn said(key: &str, done: usize, total: usize) -> String {
    let (done, total) = (done.to_string(), total.to_string());
    text_with(key, &[("done", &done), ("total", &total)])
}

fn drawn(visit: &Visit, request: Page, step: Step) -> Response {
    let step = Step {
        here: link_to(visit.guild_id(), PATH),
        text: Some(kept_texts(texts::TEXTS)),
        ..step
    };
    render_page(request, PART, None, NAME, &step)
}

async fn why_not(visit: &Visit, request: &Page, failure: Failure) -> Response {
    let address = OpenedPage::of(visit, request, PATH).address();
    refused(request, failure, &address).await
}

/// `POST /tickets/config/import/scan`: what the next channels hold.
pub async fn search_foreign_tickets(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let read: Result<Found, Failure> = async {
        let (_, body) = sent_form_and_values::<ForeignTicketSearch>(&request).await?;
        let found = answer_of_write(foreign_tickets::scan(
            visit.engine(),
            Own(visit.member.clone()),
            JsonBody(Value::Object(body)),
        ))
        .await?;
        Ok(from_value(found)?)
    }
    .await;
    let found = match read {
        Ok(found) => found,
        Err(failure) => return Ok(why_not(&visit, &request, failure).await),
    };
    let sent = sent_fields(&request);
    let unreadable = count_in(&sent, "unreadable") + found.unreadable;
    let is_over = found.next_offset.is_none();
    let step = Step {
        progress: found.next_offset.map_or_else(String::new, |offset| {
            said("ti_scanning", offset, found.total)
        }),
        search: Some(Search {
            categories: list_in(&sent, "categoryIds"),
            next: found.next_offset,
            found: count_in(&sent, "found") + found.candidates.len(),
            unreadable,
            warning: if is_over && unreadable > 0 {
                text_with("ti_unreadable", &[("count", &unreadable.to_string())])
            } else {
                String::new()
            },
        }),
        lines: found.candidates.into_iter().map(Line::from).collect(),
        ..Step::default()
    };
    Ok(drawn(&visit, request, step))
}

/// `POST /tickets/config/import/apply`: takes the next ones over.
pub async fn take_foreign_tickets(
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    let taken: Result<_, Failure> = async {
        let (_, mut body) = sent_form_and_values::<ForeignTickets>(&request).await?;
        let picked = body.remove("channelIds").unwrap_or_default();
        let mut now: Vec<String> = from_value(picked)?;
        let later = now.split_off(Ord::min(BATCH, now.len()));
        body.insert("channelIds".into(), json!(now));
        let taken = answer_of_write(foreign_tickets::apply(
            visit.engine(),
            Own(visit.member.clone()),
            JsonBody(Value::Object(body)),
        ))
        .await?;
        Ok((from_value::<Taken>(taken)?, now.len(), later))
    }
    .await;
    let (taken, tried, later) = match taken {
        Ok(taken) => taken,
        Err(failure) => return Ok(why_not(&visit, &request, failure).await),
    };
    let sent = sent_fields(&request);
    let imported = count_in(&sent, "imported") + taken.imported;
    let failed = count_in(&sent, "failed") + taken.failed.len();
    let total = Ord::max(count_in(&sent, "total"), tried + later.len());
    let done = text_with(
        "ti_done",
        &[
            ("imported", &imported.to_string()),
            ("failed", &failed.to_string()),
        ],
    );
    if later.is_empty() {
        let nothing_left = drawn(&visit, request, Step::default());
        let detail = json!({ "imported": imported });
        return Ok(telling_script(nothing_left, Some(&done), DONE, &detail));
    }
    let step = Step {
        progress: said("ti_importing", total - later.len(), total),
        taking: Some(Taking {
            channels: later.join(","),
            categories: list_in(&sent, "categoryIds"),
            posts_panel: sent.contains_key("postPanel"),
            keeps_transcripts: sent.contains_key("transcripts"),
            total,
            imported,
            failed,
            done,
        }),
        ..Step::default()
    };
    Ok(drawn(&visit, request, step))
}

//! The transcripts of the closed tickets and of `/transcript`: found by the name
//! of their channel or by their messages, read in place, deleted by who
//! manages the settings.
mod bot_answers;
mod opened_transcript;

use runique::chrono_tz::Tz;
use runique::{prelude::*, translation::current_lang};

use super::{PATH, Rights};
use base_settings::SETTINGS;
use bot_answers::{ListAnswer, ReadAnswer, Summary};
use dashboard_frame::{people::shown_members::MemberFiles, visit::member_visit::Visit};
use guild_tickets::records::transcript_reading;
use opened_transcript::{Reader, ShownHits, confirm_of, hits_of, participants};
use tools::{
    answers::route_answers::{path_with, query_in, read_answer},
    page::page_links::{link_to, query_of},
    writing::translated_texts::{number, text, text_with},
};

const PAGE_SIZE: usize = 50;

/// Below it, the bot looks for the name of the channel only.
const CONTENT_SEARCH_MIN: usize = 3;

/// What the address asks: `?q=…&offset=…&transcript=…`.
#[derive(Deserialize, Default)]
#[serde(default)]
pub struct Asked {
    q: String,
    offset: usize,
    transcript: String,
}

/// What `ticket_transcripts` shows.
#[derive(Serialize)]
pub struct Transcripts<'a> {
    query: &'a str,
    /// The bot looked in the messages too.
    is_content_search: bool,
    /// `None` when the bot doesn't answer.
    rows: Option<Vec<Row<'a>>>,
    /// The address of the next ones.
    more: Option<String>,
    /// The list's address, without the next ones.
    list: &'a str,
    reader: Option<Reader<'a>>,
    /// Who manages the settings deletes them.
    deletes: bool,
}

#[derive(Serialize)]
struct Row<'a> {
    id: &'a str,
    channel: &'a str,
    is_ticket: bool,
    /// Empty for the whole channel.
    period: String,
    created: String,
    opens: String,
    confirm: String,
    hits: Option<ShownHits>,
}

/// What the bot answered, and what it was asked.
pub struct Read {
    query: String,
    offset: usize,
    id: String,
    is_content_search: bool,
    /// The address of the list, without the next ones.
    list: String,
    /// `None` when the bot doesn't answer.
    answer: Option<ListAnswer>,
    /// The transcript opened, `None` inside when it can't be read.
    opened: Option<Option<ReadAnswer>>,
}

/// The tab with `values` in its address.
fn address(guild: &str, values: &[(&str, &str)]) -> String {
    link_to(guild, &format!("{PATH}/transcripts{}", query_of(values)))
}

impl Read {
    pub async fn of(visit: &Visit, asked: Asked) -> Self {
        let query = asked.q.trim().to_string();
        let list_path = format!(
            "/tickets/transcripts?limit={PAGE_SIZE}&offset={}&includeTotal=false&q={}",
            asked.offset,
            runique::urlencoding::encode(&query)
        );
        let id = asked.transcript;
        let is_part_of_id =
            |letter: char| letter.is_ascii_alphanumeric() || matches!(letter, '_' | '-');
        let is_id = !id.is_empty() && id.chars().all(is_part_of_id);
        let member = &visit.member;
        let (answer, opened) = tokio::join!(
            read_answer(async {
                let query = query_in(&list_path)?;
                transcript_reading::read(visit.engine(), member.clone(), query).await
            }),
            async {
                if !is_id {
                    return None;
                }
                let read = read_answer(async {
                    let transcript = path_with("transcript_id", &id)?;
                    transcript_reading::read_one(visit.engine(), member.clone(), transcript).await
                });
                Some(read.await)
            }
        );
        Self {
            is_content_search: query.chars().count() >= CONTENT_SEARCH_MIN,
            list: address(visit.guild_id(), &[("q", &query)]),
            query,
            offset: asked.offset,
            id,
            answer,
            opened,
        }
    }

    pub fn shown(
        &self,
        visit: &Visit,
        rights: &Rights,
        files: &MemberFiles<'_>,
        zone: &Tz,
    ) -> Transcripts<'_> {
        let (guild, query) = (visit.guild_id(), self.query.as_str());
        let answer = self.answer.as_ref();
        let is_full = answer.is_some_and(|answer| answer.transcripts.len() == PAGE_SIZE);
        Transcripts {
            query,
            is_content_search: self.is_content_search,
            rows: answer.map(|answer| {
                let rows = answer.transcripts.iter();
                rows.map(|summary| self.row(guild, summary, zone)).collect()
            }),
            more: is_full.then(|| {
                let next = (self.offset + PAGE_SIZE).to_string();
                address(guild, &[("q", query), ("offset", &next)])
            }),
            list: &self.list,
            reader: self
                .opened
                .as_ref()
                .map(|answer| self.reader(answer.as_ref(), files, zone)),
            deletes: rights.manages,
        }
    }

    fn row<'a>(&self, guild: &str, summary: &'a Summary, zone: &Tz) -> Row<'a> {
        let hits = summary.hits.as_ref().filter(|_| self.is_content_search);
        Row {
            id: &summary.id,
            channel: &summary.channel_name,
            is_ticket: is_ticket(&summary.channel_name),
            period: period_of(summary, zone).unwrap_or_default(),
            created: short_date(&summary.created_at, zone),
            opens: address(guild, &[("q", &self.query), ("transcript", &summary.id)]),
            confirm: confirm_of(summary),
            hits: hits.map(|hits| hits_of(hits, &summary.channel_name, zone)),
        }
    }

    fn reader(
        &self,
        answer: Option<&ReadAnswer>,
        files: &MemberFiles<'_>,
        zone: &Tz,
    ) -> Reader<'_> {
        let summary = answer.map(|answer| &answer.transcript);
        let conversation = answer.map(|answer| &answer.conversation);
        let channel = summary.map_or("", |summary| &summary.channel_name);
        let count = conversation.map_or(0, |conversation| conversation.messages.len());
        Reader {
            id: &self.id,
            title: format!("#{channel}"),
            subtitle: summary.map_or_else(String::new, |summary| {
                let period = period_of(summary, zone);
                let period = period.unwrap_or_else(|| text("e1_tickets_period_all"));
                let date = short_date(&summary.created_at, zone);
                text_with("tkr2_reader_sub", &[("period", &period), ("date", &date)])
            }),
            messages: conversation.map(|conversation| conversation.shown(zone)),
            count: text_with("tkr2_reader_count", &[("count", &number(count as i64))]),
            participants: conversation
                .map(|conversation| participants(conversation, files))
                .unwrap_or_default(),
            search: if self.is_content_search {
                &self.query
            } else {
                ""
            },
            public_page: format!("{}/transcripts/{}", SETTINGS.dashboard_url, self.id),
            closes_to: &self.list,
            confirm: summary.map(confirm_of).unwrap_or_default(),
        }
    }
}

/// A ticket's channel, else that of a `/transcript`.
fn is_ticket(channel: &str) -> bool {
    ["ticket-", "fermé-", "fermer-"]
        .iter()
        .any(|start| channel.starts_with(start))
}

/// `21/12/2026`, or `12/21/2026`.
fn short_date(date: &DateTime<Utc>, zone: &Tz) -> String {
    let form = if current_lang().code() == "fr" {
        "%d/%m/%Y"
    } else {
        "%-m/%-d/%Y"
    };
    date.with_timezone(zone).format(form).to_string()
}

/// `01/12/2026 → 21/12/2026`; `None` for the whole channel.
fn period_of(summary: &Summary, zone: &Tz) -> Option<String> {
    let (start, end) = summary.start_time.zip(summary.end_time)?;
    Some(format!(
        "{} → {}",
        short_date(&start, zone),
        short_date(&end, zone)
    ))
}

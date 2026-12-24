//! The transcripts of the closed tickets and of `/transcript`: found by the name
//! of their channel or by their messages, read in place, deleted by who
//! manages the settings.
mod bot_answers;
mod opened_transcript;

use chrono_tz::Tz;
use runique::{prelude::*, translation::current_lang};

use super::{PATH, Rights};
use base::settings::SETTINGS;
use bot_answers::{ListAnswer, ReadAnswer, Summary};
use guild_tickets::records::transcript_reading;
use opened_transcript::{Reader, ShownHits, confirm_of, hits_of, participants};
use pages_core::dashboard::shared::{
    answers::route_answers::{path_with, query_in, read_answer},
    page::{
        member_visit::Visit,
        page_links::{link_to, query_of},
    },
    people::shown_members::MemberFiles,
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
pub struct Transcripts {
    query: String,
    /// The bot looked in the messages too.
    is_content_search: bool,
    /// `None` when the bot doesn't answer.
    rows: Option<Vec<Row>>,
    /// The address of the next ones.
    more: Option<String>,
    /// The list's address, without the next ones.
    list: String,
    reader: Option<Reader>,
    /// Who manages the settings deletes them.
    deletes: bool,
}

#[derive(Serialize)]
struct Row {
    id: String,
    channel: String,
    is_ticket: bool,
    /// Empty for the whole channel.
    period: String,
    created: String,
    opens: String,
    confirm: String,
    hits: Option<ShownHits>,
}

pub async fn load(
    visit: &Visit,
    rights: &Rights,
    files: &MemberFiles<'_>,
    zone: &Tz,
    asked: Asked,
) -> Transcripts {
    let query = asked.q.trim().to_string();
    let is_content_search = query.chars().count() >= CONTENT_SEARCH_MIN;
    let list_path = format!(
        "/tickets/transcripts?limit={PAGE_SIZE}&offset={}&includeTotal=false&q={}",
        asked.offset,
        urlencoding::encode(&query)
    );
    let id = asked.transcript;
    let is_id = !id.is_empty()
        && id
            .chars()
            .all(|character| character.is_ascii_alphanumeric() || matches!(character, '_' | '-'));
    let (answer, read) = tokio::join!(
        read_answer::<ListAnswer>(async {
            transcript_reading::read(visit.engine(), visit.member.clone(), query_in(&list_path)?)
                .await
        }),
        async {
            if is_id {
                Some(
                    read_answer::<ReadAnswer>(async {
                        transcript_reading::read_one(
                            visit.engine(),
                            visit.member.clone(),
                            path_with("transcript_id", &id)?,
                        )
                        .await
                    })
                    .await,
                )
            } else {
                None
            }
        }
    );
    let guild = visit.guild_id();
    let list = link_to(
        guild,
        &format!("{PATH}/transcripts{}", query_of(&[("q", &query)])),
    );
    let opens = |id: &str| {
        link_to(
            guild,
            &format!(
                "{PATH}/transcripts{}",
                query_of(&[("q", query.as_str()), ("transcript", id)])
            ),
        )
    };
    let more = answer
        .as_ref()
        .filter(|answer| answer.transcripts.len() == PAGE_SIZE)
        .map(|_| {
            let next = (asked.offset + PAGE_SIZE).to_string();
            link_to(
                guild,
                &format!(
                    "{PATH}/transcripts{}",
                    query_of(&[("q", &query), ("offset", &next)])
                ),
            )
        });
    let rows = answer.map(|answer| {
        answer
            .transcripts
            .into_iter()
            .map(|summary| Row {
                opens: opens(&summary.id),
                confirm: confirm_of(&summary),
                period: period_of(&summary, zone).unwrap_or_default(),
                created: short_date(&summary.created_at, zone),
                is_ticket: is_ticket(&summary.channel_name),
                hits: summary
                    .hits
                    .filter(|_| is_content_search)
                    .map(|hits| hits_of(hits, &summary.channel_name, zone)),
                channel: summary.channel_name,
                id: summary.id,
            })
            .collect()
    });
    let reader = read.map(|answer| {
        let shown = answer.as_ref().map(|answer| &answer.transcript);
        let channel = shown.map_or_else(String::new, |summary| summary.channel_name.clone());
        Reader {
            title: format!("#{channel}"),
            subtitle: shown.map_or_else(String::new, |summary| {
                text_with(
                    "tkr2_reader_sub",
                    &[
                        (
                            "period",
                            &period_of(summary, zone)
                                .unwrap_or_else(|| text("e1_tickets_period_all")),
                        ),
                        ("date", &short_date(&summary.created_at, zone)),
                    ],
                )
            }),
            participants: answer
                .as_ref()
                .map(|answer| participants(&answer.conversation, files))
                .unwrap_or_default(),
            count: text_with(
                "tkr2_reader_count",
                &[(
                    "count",
                    &number(
                        answer
                            .as_ref()
                            .map_or(0, |answer| answer.conversation.messages.len())
                            as i64,
                    ),
                )],
            ),
            messages: answer
                .as_ref()
                .map(|answer| answer.conversation.shown(zone)),
            search: if is_content_search {
                query.clone()
            } else {
                String::new()
            },
            public_page: format!("{}/transcripts/{id}", SETTINGS.dashboard_url),
            closes_to: list.clone(),
            confirm: shown.map(confirm_of).unwrap_or_default(),
            id: id.clone(),
        }
    });
    Transcripts {
        deletes: rights.manages,
        query,
        is_content_search,
        rows,
        more,
        list,
        reader,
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

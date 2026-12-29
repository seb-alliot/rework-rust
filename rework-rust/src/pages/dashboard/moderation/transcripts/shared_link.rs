//! `/t/{token}`: a transcript read by whoever has its link. The bot already removed,
//! masked and renamed what had to be; it also ends the link, or asks to sign in.
use runique::chrono_tz::Tz;
use runique::{
    axum::{extract::Request, http::header},
    prelude::*,
};

use super::{
    bot_answers::{Detail, Meta},
    entries::{Around, ShownEntries},
};
use base_bot::relay::read_from_bot;
use dashboard_frame::rendered;
use tools::{
    discord::discord_conversation::ShownMessage,
    writing::{
        kept_texts::kept_texts,
        local_dates::{DatedText, LocalDate, Written},
        translated_texts::{Texts, text, text_with},
    },
};

const TEMPLATE: &str = "pages/shared_transcript.html";

/// The most messages shown.
const MOST_MESSAGES: usize = 500;

const LONGEST_TOKEN: usize = 128;

const TEXTS: &[&str] = &[
    "d7_ts_login_discord",
    "d7_ts_show_more",
    "dui_edited",
    "dui_interaction_used",
    "dui_reactions",
    "dui_reply",
    "dui_reply_unavailable",
    "dui_spoiler",
    "lgj_role",
    "tl_anchor_badge",
    "tl_deleted_badge",
    "tl_entries_label",
    "tl_no_entries",
    "tl_removed_badge",
    "tls_clear",
    "tls_clear_title",
    "tls_count_of",
    "tls_no_match",
    "tls_search_label",
    "tls_search_ph",
    "tls_select_all",
    "tls_select_all_title",
    "tls_selected",
    "tls_selected_one",
    "tls_toolbar_label",
    "tls_types_label",
];

/// What the page shows: a `record`, or why there is none.
#[derive(Serialize)]
struct SharedTranscript {
    title: String,
    problem: Option<String>,
    /// Where a visitor signs in, to come back here.
    sign_in: Option<String>,
    record: Option<Record>,
    text: &'static Texts,
}

/// Its dates are UTC until the browser writes them where it is.
#[derive(Serialize)]
struct Record {
    period: Option<DatedText>,
    gap: Option<DatedText>,
    notes: Option<String>,
    /// For a transcript of logs.
    entries: Option<ShownEntries>,
    /// For the others.
    messages: Option<Vec<ShownMessage>>,
}

pub async fn shared_transcript(Path(token): Path<String>, request: Request) -> Response {
    let (parts, body) = request.into_parts();
    let answer = if is_token(&token) {
        read_from_bot::<Detail>(&parts, &format!("/api/public/t/{token}")).await
    } else {
        Err(StatusCode::NOT_FOUND)
    };
    let shown = SharedTranscript::of(answer, &token);
    let mut page = rendered(Request::from_parts(parts, body), TEMPLATE, "shared", &shown).await;
    // A link that ended stops at once, and its address isn't told to anyone.
    for (name, value) in [
        (header::CACHE_CONTROL, "private, no-cache"),
        (header::REFERRER_POLICY, "no-referrer"),
        (
            header::HeaderName::from_static("x-robots-tag"),
            "noindex, nofollow",
        ),
    ] {
        page.headers_mut()
            .insert(name, HeaderValue::from_static(value));
    }
    page
}

fn is_token(token: &str) -> bool {
    let is_safe = |byte: u8| byte.is_ascii_alphanumeric() || matches!(byte, b'_' | b'-');
    (1..=LONGEST_TOKEN).contains(&token.len()) && token.bytes().all(is_safe)
}

impl SharedTranscript {
    fn of(answer: Result<Detail, StatusCode>, token: &str) -> Self {
        let read = answer.and_then(|detail| {
            let record = Record::of(&detail).ok_or(StatusCode::BAD_GATEWAY)?;
            Ok((detail.meta.title, record))
        });
        let mut shown = Self {
            title: text("tl_pub_title"),
            problem: None,
            sign_in: None,
            record: None,
            text: kept_texts(TEXTS),
        };
        match read {
            Ok((title, record)) => {
                if let Some(title) = title.filter(|title| !title.is_empty()) {
                    shown.title = title;
                }
                shown.record = Some(record);
            }
            Err(status) => {
                shown.problem = Some(text(match status {
                    StatusCode::UNAUTHORIZED => "tl_pub_login_required",
                    StatusCode::GONE => "tl_pub_gone",
                    StatusCode::NOT_FOUND => "tl_pub_not_found",
                    _ => "tl_pub_error",
                }));
                shown.sign_in = (status == StatusCode::UNAUTHORIZED)
                    .then(|| format!("/api/auth/discord/login?returnTo=/t/{token}"));
            }
        }
        shown
    }
}

impl Record {
    /// `None` when it can't be read.
    fn of(detail: &Detail) -> Option<Self> {
        let meta = &detail.meta;
        let (entries, messages) = if meta.is_of_logs() {
            let around = Around {
                guild_id: "",
                address: String::new(),
                is_editable: false,
                meta,
                roles: &HashMap::new(),
                zone: &Tz::UTC,
            };
            (Some(ShownEntries::of(&detail.entries()?, &around)), None)
        } else {
            let mut conversation = detail.conversation()?;
            conversation.messages.truncate(MOST_MESSAGES);
            (None, Some(conversation.shown(&Tz::UTC)))
        };
        Some(Self {
            period: period(meta),
            gap: meta
                .gaps
                .first()
                .map(|gap| DatedText::of("tl_gap_banner", precise(&gap.before))),
            notes: meta.notes.clone().filter(|notes| !notes.is_empty()),
            entries,
            messages,
        })
    }
}

/// `Du {from} au {to} · {count} entrées`
fn period(meta: &Meta) -> Option<DatedText> {
    let (start, end) = (meta.start_time?, meta.end_time?);
    let count = meta.message_count.to_string();
    let sentence = text_with(
        "tl_viewer_sub",
        &[("from", "{date}"), ("to", "{time}"), ("count", &count)],
    );
    Some(DatedText::said_at_time(
        &sentence,
        precise(&start),
        precise(&end),
    ))
}

fn precise(date: &DateTime<Utc>) -> LocalDate {
    LocalDate::of(date, Written::Precise, &Tz::UTC)
}

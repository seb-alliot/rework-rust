//! `/members/{user_id}/messages`: what the member wrote, looked for on Discord by the bot
//! in the channels the reader may read. Asked for by the section of the sheet.
use runique::chrono_tz::Tz;
use runique::{
    axum::extract::rejection::PathRejection, http::request::Request as Page, prelude::*,
};

use super::{InPath, PATH};
use base_web::response::Failure;
use base_writing::format::is_discord_id;
use dashboard_frame::visit::member_visit::Visit;
use tools::{
    page::page_links::link_to,
    writing::{
        kept_texts::kept_texts,
        local_dates::{LocalDate, Written},
        translated_texts::{Texts, text_with},
    },
};

const TEMPLATE: &str = "pages/dashboard/moderation/_member_messages.html";

const TEXTS: &[&str] = &[
    "mp_load_more",
    "mp_search_empty",
    "mp_search_indexing",
    "mp_search_no_text",
    "mp_search_open",
];

const DISCORD: &str = "https://discord.com/";

#[derive(Default, Deserialize)]
#[serde(default)]
struct Asked {
    q: String,
    /// How many were read before: the next ones are then added to them.
    offset: Option<u32>,
}

#[derive(Default, Deserialize)]
#[serde(default, rename_all = "camelCase")]
struct Answer {
    /// Discord isn't ready to search this server yet.
    indexing: bool,
    results: Vec<BotMessage>,
    next_offset: Option<u32>,
}

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
struct BotMessage {
    channel_name: String,
    created_at: DateTime<Utc>,
    content: String,
    attachments: i64,
    url: String,
}

/// As `components/member_sheet/message_search.html` takes it.
#[derive(Default, Serialize)]
struct Found {
    error: String,
    is_indexing: bool,
    messages: Vec<Message>,
    more: Option<String>,
}

#[derive(Serialize)]
struct Message {
    channel: String,
    date: LocalDate,
    text: String,
    url: String,
    attachments: String,
}

#[derive(Serialize)]
struct MessagesPart {
    found: Found,
    /// Those after the ones already shown.
    continues: bool,
    text: &'static Texts,
}

pub async fn member_messages(
    Extension(engine): Extension<AEngine>,
    in_path: Result<Path<InPath>, PathRejection>,
    visit: Visit,
    request: Page,
) -> Result<Response, Failure> {
    let user_id = match in_path {
        Ok(Path(InPath { user_id })) if is_discord_id(&user_id) => user_id,
        _ => return Ok(StatusCode::NOT_FOUND.into_response()),
    };
    let asked: Asked = request.query().unwrap_or_default();
    let query = |offset: u32| {
        format!(
            "?q={}&offset={offset}",
            runique::urlencoding::encode(&asked.q)
        )
    };
    let path = format!(
        "{PATH}/{user_id}/messages{}",
        query(asked.offset.unwrap_or_default())
    );
    let zone = visit.timezone(&engine).await?;
    let found = match visit.ask_bot_to_work_or_say::<Answer>(&path).await {
        Err(error) => Found {
            error,
            ..Found::default()
        },
        Ok(answer) => Found {
            is_indexing: answer.indexing,
            more: answer.next_offset.map(|offset| {
                let here = format!("{PATH}/{user_id}/messages{}", query(offset));
                link_to(visit.guild_id(), &here)
            }),
            messages: answer
                .results
                .into_iter()
                .map(|message| message.shown(&zone))
                .collect(),
            ..Found::default()
        },
    };
    let part = MessagesPart {
        // What went wrong is said in place of the whole list.
        continues: asked.offset.is_some() && found.error.is_empty() && !found.is_indexing,
        found,
        text: kept_texts(TEXTS),
    };
    Ok(visit.show_part(TEMPLATE, "part", &part).await)
}

impl BotMessage {
    fn shown(self, zone: &Tz) -> Message {
        Message {
            channel: self.channel_name,
            date: LocalDate::of(&self.created_at, Written::DayAndTime, zone),
            text: self.content,
            url: Some(self.url)
                .filter(|url| url.starts_with(DISCORD))
                .unwrap_or_default(),
            attachments: match self.attachments {
                0 => String::new(),
                count => text_with("mp_search_attachments", &[("count", &count.to_string())]),
            },
        }
    }
}

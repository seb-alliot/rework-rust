//! The last messages of the sanctioned, found on Discord, and the transcripts made of
//! those picked.
mod found_messages;
mod searched;

use runique::{
    http::request::Request as Page,
    prelude::{serde_json, *},
};

use super::adding;
use crate::writes::sent_field;
use base_web::response::Failure;
use dashboard_frame::visit::member_visit::{OwnVisit, Visit, render_page};
use found_messages::FoundMessages;
use guild_sanction_evidence::{
    messages,
    transcripts::{self, Selection},
};
use searched::Answer;
use tools::{
    forms::{htmx_forms::check_action, htmx_places::filling},
    writing::{
        kept_texts::kept_texts,
        translated_texts::{Texts, text, text_with},
    },
};

const FOUND: &str = "pages/dashboard/security/sanctions/evidence/_messages.html";
const MADE: &str = "pages/dashboard/security/sanctions/evidence/_transcribed.html";
const REFUSED: &str = "pages/dashboard/security/sanctions/evidence/_refused.html";
/// Where the search says why it found nothing.
const REFUSAL_PLACE: &str = "#sc-discord-error";
const MOST_SEARCHED: u16 = 200;

const MADE_TEXTS: &[&str] = &["sev_done"];

#[derive(Deserialize)]
#[serde(rename_all = "camelCase")]
pub struct Searched {
    sanction_id: String,
    #[serde(default)]
    limit: String,
}

/// What `_refused.html` shows.
#[derive(Serialize)]
struct Refusal {
    why: String,
}

/// What `_transcribed.html` shows.
#[derive(Serialize)]
struct Made {
    /// Empty when no transcript is made.
    summary: String,
    errors: Vec<String>,
    text: &'static Texts,
}

/// `GET /security/sanctions/evidence/messages?sanctionId=&limit=`: they are looked
/// for in all the channels the bot reads.
pub async fn find_messages(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Searched>,
    visit: Visit,
) -> Result<Response, Failure> {
    let zone = visit.timezone(&engine).await?;
    let limit = asked.limit.trim().parse::<u16>().unwrap_or(1);
    let most = usize::from(Ord::clamp(limit, 1, MOST_SEARCHED));
    let found = Box::pin(messages::search(
        &engine,
        &visit.member,
        &asked.sanction_id,
        most,
    ))
    .await;
    let found = match found {
        Ok(found) => serde_json::from_value::<Answer>(found)?,
        Err(refusal) => {
            let why = refusal.said();
            let refusal = Refusal {
                why: why.unwrap_or_else(|| text("sev_fetch_error")),
            };
            let said = visit.show_part(REFUSED, "refusal", &refusal).await;
            return Ok(filling(REFUSAL_PLACE, said));
        }
    };
    let address = format!("{}/messages", super::address(visit.guild_id()));
    let shown = FoundMessages::of(found, address, asked.sanction_id, &zone);
    Ok(visit.show_part(FOUND, "found", &shown).await)
}

/// `POST /security/sanctions/evidence/messages`: one transcript for each channel of the
/// messages picked, sent as `channel:message`.
pub async fn transcribe_messages(
    Extension(engine): Extension<AEngine>,
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let picked = selections(sent_field(&request, "messages"));
    let sanction_id = sent_field(&request, "sanctionId").trim();
    let made = transcripts::transcribe(&engine, &visit.member, sanction_id, picked).await;
    let (made, errors) = match made {
        Ok((made, refused)) => {
            let errors = refused.into_iter().map(|refused| refused.error);
            (made, errors.collect())
        }
        Err(refusal) => {
            let why = refusal.said();
            (
                Vec::new(),
                vec![why.unwrap_or_else(|| text("sev_generate_error"))],
            )
        }
    };
    let links: Vec<String> = made.into_iter().map(|one| one.url).collect();
    let shown = Made {
        summary: if links.is_empty() {
            String::new()
        } else {
            counted("sev_transcripts_added", links.len())
        },
        errors,
        text: kept_texts(MADE_TEXTS),
    };
    let part = render_page(request, MADE, None, "made", &shown);
    Ok(if links.is_empty() {
        part
    } else {
        adding(part, &links)
    })
}

/// `picked`, `channel:message` one after the other, by channel.
fn selections(picked: &str) -> Vec<Selection> {
    let mut selections: Vec<Selection> = Vec::new();
    for (channel_id, message) in picked.split(',').filter_map(|one| one.split_once(':')) {
        match selections
            .iter_mut()
            .find(|one| one.channel_id == channel_id)
        {
            Some(selection) => selection.message_ids.push(message.to_string()),
            None => selections.push(Selection {
                channel_id: channel_id.to_string(),
                message_ids: vec![message.to_string()],
            }),
        }
    }
    selections
}

/// The text `name` for `count` things, which has one of its own above one.
fn counted(name: &str, count: usize) -> String {
    counted_with(name, count, &[])
}

fn counted_with(name: &str, count: usize, values: &[(&str, &str)]) -> String {
    let name = format!("{name}_{}", if count > 1 { "other" } else { "one" });
    let count = count.to_string();
    let values: Vec<(&str, &str)> = [("count", count.as_str())]
        .into_iter()
        .chain(values.iter().copied())
        .collect();
    text_with(&name, &values)
}

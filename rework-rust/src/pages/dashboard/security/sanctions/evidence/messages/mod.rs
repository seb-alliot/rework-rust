//! The last messages of the sanctioned, which the bot finds on Discord, and the
//! transcripts it makes of those picked.
mod bot_answers;
mod found_messages;

use runique::{
    http::request::Request as Page,
    prelude::{
        serde_json::{self, json},
        *,
    },
};

use super::adding;
use crate::writes::sent_field;
use base_web::response::Failure;
use bot_answers::{Answer, MadeAnswer};
use dashboard_frame::visit::member_visit::{OwnVisit, Visit, render_page};
use found_messages::FoundMessages;
use tools::{
    answers::refusal_texts::refusal_text,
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

/// `GET /security/sanctions/evidence/messages?sanctionId=&limit=`: the bot looks for
/// them in all the channels it reads, and checks who may.
pub async fn find_messages(
    Extension(engine): Extension<AEngine>,
    Query(asked): Query<Searched>,
    visit: Visit,
) -> Result<Response, Failure> {
    let zone = visit.timezone(&engine).await?;
    let limit = asked.limit.trim().parse::<u16>().unwrap_or(1);
    let path = format!(
        "/sanctions/reports/discord-messages?sanctionId={}&limit={}",
        urlencoding::encode(&asked.sanction_id),
        Ord::clamp(limit, 1, MOST_SEARCHED),
    );
    let found = match visit.ask_bot_to_work_or_say::<Answer>(&path).await {
        Ok(found) => found,
        Err(why) => {
            let refusal = Refusal {
                why: if why.is_empty() {
                    text("sev_fetch_error")
                } else {
                    why
                },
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
    OwnVisit(visit): OwnVisit,
    request: Page,
) -> Result<Response, Failure> {
    check_action(&request).await?;
    let picked = selections(sent_field(&request, "messages"));
    let body = json!({
        "sanctionId": sent_field(&request, "sanctionId"),
        "selections": picked,
    });
    let path = "/sanctions/reports/discord-transcripts";
    let answer = visit.send_to_bot(Method::POST, path, &body).await;
    let (made, errors) = match answer {
        Ok(answer) => {
            let answer = serde_json::from_value::<MadeAnswer>(answer).unwrap_or_default();
            let errors = answer.errors.into_iter().map(|refused| refused.error);
            (answer.results, errors.collect())
        }
        Err(refusal) => {
            let why = refusal_text(refusal);
            let why = if why.is_empty() {
                text("sev_generate_error")
            } else {
                why
            };
            (Vec::new(), vec![why])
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

/// The messages of a channel, as the bot takes them.
#[derive(Serialize)]
#[serde(rename_all = "camelCase")]
struct Selection<'a> {
    channel_id: &'a str,
    message_ids: Vec<&'a str>,
}

/// `picked`, `channel:message` one after the other, by channel.
fn selections(picked: &str) -> Vec<Selection<'_>> {
    let mut selections: Vec<Selection<'_>> = Vec::new();
    for (channel_id, message) in picked.split(',').filter_map(|one| one.split_once(':')) {
        match selections
            .iter_mut()
            .find(|one| one.channel_id == channel_id)
        {
            Some(selection) => selection.message_ids.push(message),
            None => selections.push(Selection {
                channel_id,
                message_ids: vec![message],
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
